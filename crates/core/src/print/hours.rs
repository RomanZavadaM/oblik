//! Друк табеля: типова форма № П-5 та два робочі види з тих самих даних.

use super::{data, template::Data, words};
use crate::input::parse_scaled;
use crate::scaled;
use crate::timesheet::{timesheet, TimeRow, Timesheet};
use oblik_storage::rusqlite::Connection;
use oblik_storage::{Error, Result};

/// Групи неявок у порядку граф форми П-5.
const GROUPS: [&str; 12] = [
    "8-10",
    "11-15,17,22",
    "18",
    "19",
    "16",
    "20",
    "21",
    "23",
    "24",
    "25",
    "26-27",
    "28-30",
];

fn hundredths(text: &str) -> i64 {
    parse_scaled(text, 2).unwrap_or(0)
}

/// `750` → `7,5`; нуль не показується.
fn number(value: i64) -> String {
    if value == 0 {
        return String::new();
    }
    scaled(value, 2)
        .trim_end_matches('0')
        .trim_end_matches(',')
        .to_string()
}

fn count(n: u32) -> String {
    if n == 0 {
        String::new()
    } else {
        n.to_string()
    }
}

fn absent(row: &TimeRow, groups: &[&str]) -> u32 {
    row.absences
        .iter()
        .filter(|a| groups.contains(&a.group.as_str()))
        .map(|a| a.days)
        .sum()
}

fn all_absent(row: &TimeRow) -> u32 {
    row.absences.iter().map(|a| a.days).sum()
}

fn day_cell(value: impl Into<String>, rest: bool) -> Data {
    let mut d = Data::default();
    d.set("v", value).flag("rest", rest);
    d
}

/// Половина місяця у формі П-5: години над позначенням, 16 граф.
fn half(sheet: &Timesheet, row: &TimeRow, from: usize) -> (Vec<Data>, Vec<Data>) {
    let to = if from == 0 { 15 } else { row.days.len() };
    let (mut hours, mut codes) = (Vec::new(), Vec::new());
    for i in from..from + 16 {
        let cell = row.days.get(i).filter(|_| i < to);
        let rest = cell.is_some() && sheet.calendar.get(i) == Some(&"rest");
        // для неявки в робочий день пишуться невідпрацьовані години за графіком
        let time = cell.map_or("", |c| {
            if c.code.is_empty() {
                ""
            } else if c.hours.is_empty() {
                &c.plan
            } else {
                &c.hours
            }
        });
        hours.push(day_cell(time, rest));
        codes.push(day_cell(cell.map_or("", |c| c.code.as_str()), rest));
    }
    (hours, codes)
}

/// Табельний номер і тарифна ставка працівників табеля.
fn person_codes(
    c: &Connection,
    sheet: &Timesheet,
) -> Result<std::collections::BTreeMap<String, (String, i64)>> {
    use crate::salary::{value, Src};
    let mut out = std::collections::BTreeMap::new();
    if crate::meta::table(c, "Сотрудники", None)?.is_none() {
        return Ok(out);
    }
    let people = Src::open(c, "Сотрудники", None)?;
    let rates = match crate::meta::table(c, "ТекущаяТарифнаяСтавкаСотрудников", None)?
    {
        Some(_) => Some(Src::open(c, "ТекущаяТарифнаяСтавкаСотрудников", None)?),
        None => None,
    };
    let moves = crate::moves::Moves::read(c)?;
    let last = format!("{}-{:02}", sheet.month, sheet.calendar.len());
    for row in &sheet.rows {
        let member = value(&row.employee)?;
        let code = people
            .one(c, "ID", &member)
            .map(|r| crate::salary::text(&r, "Code").to_string())?;
        let rate = match &rates {
            Some(rates) => {
                let found = rates.one(c, "Сотрудник", &member)?;
                rates.number(&found, "ТекущаяТарифнаяСтавка", 2)
            }
            None => 0,
        };
        let rate = moves.on(&member, &last).salary.unwrap_or(rate);
        out.insert(row.employee.clone(), (code, rate));
    }
    Ok(out)
}

/// Заповнений вид табеля: `p5`, `grid` або `summary`.
pub(super) fn values(c: &Connection, month: &str, form: &str) -> Result<(&'static str, Data)> {
    let template = match form {
        "p5" => include_str!("../../forms/timesheet_p5.html"),
        "grid" => include_str!("../../forms/timesheet_grid.html"),
        "summary" => include_str!("../../forms/timesheet_summary.html"),
        _ => return Err(Error("Для цього документа немає такої форми.".into())),
    };
    let sheet = timesheet(c, month)?;
    let first = format!("{month}-01");
    let last = format!("{month}-{:02}", sheet.calendar.len());
    let mut d = Data::default();
    data::order_header(c, &mut d, &last)?;
    d.set("month", words::month(&first))
        .set("from", crate::date_ua(&first))
        .set("to", crate::date_ua(&last));

    let days: Vec<Data> = (0..sheet.calendar.len())
        .map(|i| day_cell((i + 1).to_string(), sheet.calendar[i] == "rest"))
        .collect();
    let numbers = |from: u32| -> Vec<Data> {
        (from..from + 16)
            .map(|n| {
                let shown =
                    (from == 1 && n <= 15) || (from == 16 && n as usize <= sheet.calendar.len());
                day_cell(if shown { n.to_string() } else { String::new() }, false)
            })
            .collect()
    };
    d.list("days", days)
        .list("first_half", numbers(1))
        .list("second_half", numbers(16));

    let known = if form == "p5" {
        person_codes(c, &sheet)?
    } else {
        Default::default()
    };
    let mut totals = [0i64; 11];
    let mut rows = Vec::new();
    for (n, row) in sheet.rows.iter().enumerate() {
        let mut r = Data::default();
        let worked = hundredths(&row.worked_hours);
        let days_worked = row.worked_days + row.rest_days;
        r.set("n", (n + 1).to_string())
            .set("name", row.name.clone())
            .set("position", row.position.clone())
            .set("days_worked", count(days_worked))
            .set("hours", number(worked))
            .set("night", row.night.clone())
            .set("evening", row.evening.clone())
            .set("overtime", row.overtime.clone())
            .set("rest_days", count(row.rest_days))
            .set("absent", count(all_absent(row)))
            .set("plan_days", count(row.plan_days))
            .set("plan_hours", row.plan_hours.clone())
            .set("missing", count(row.missing));
        match form {
            "p5" => {
                let (code, rate) = known.get(&row.employee).cloned().unwrap_or_default();
                r.set("code", code).set("rate", crate::money(rate));
                let (hours1, codes1) = half(&sheet, row, 0);
                let (hours2, codes2) = half(&sheet, row, 15);
                r.list("hours1", hours1)
                    .list("codes1", codes1)
                    .list("hours2", hours2)
                    .list("codes2", codes2);
                r.list(
                    "groups",
                    GROUPS
                        .iter()
                        .map(|g| day_cell(count(absent(row, &[g])), false))
                        .collect(),
                );
            }
            "grid" => {
                let cells = row
                    .days
                    .iter()
                    .enumerate()
                    .map(|(i, cell)| {
                        let rest = sheet.calendar[i] == "rest";
                        let text = if cell.out {
                            "×".to_string()
                        } else if !cell.hours.is_empty() {
                            cell.hours.clone()
                        } else if rest && cell.period {
                            String::new()
                        } else {
                            cell.code.clone()
                        };
                        day_cell(text, rest)
                    })
                    .collect();
                r.list("cells", cells);
            }
            _ => {
                let parts = [
                    absent(row, &["8-10"]),
                    absent(row, &["18", "19"]),
                    absent(row, &["26-27"]),
                ];
                let other = all_absent(row) - parts.iter().sum::<u32>();
                r.set("leave", count(parts[0]))
                    .set("unpaid", count(parts[1]))
                    .set("sick", count(parts[2]))
                    .set("other", count(other));
                for (total, value) in totals.iter_mut().zip([
                    i64::from(row.plan_days),
                    hundredths(&row.plan_hours),
                    i64::from(days_worked),
                    worked,
                    hundredths(&row.night),
                    hundredths(&row.overtime),
                    i64::from(parts[0]),
                    i64::from(parts[1]),
                    i64::from(parts[2]),
                    i64::from(other),
                    i64::from(row.missing),
                ]) {
                    *total += value;
                }
            }
        }
        rows.push(r);
    }
    let whole = |v: i64| count(u32::try_from(v).unwrap_or(0));
    for (i, name) in [
        "t_plan_days",
        "t_plan_hours",
        "t_days",
        "t_hours",
        "t_night",
        "t_overtime",
        "t_leave",
        "t_unpaid",
        "t_sick",
        "t_other",
        "t_missing",
    ]
    .iter()
    .enumerate()
    {
        let hours = matches!(i, 1 | 3 | 4 | 5);
        d.set(
            name,
            if hours {
                number(totals[i])
            } else {
                whole(totals[i])
            },
        );
    }
    let missing: u32 = sheet.rows.iter().map(|r| r.missing).sum();
    d.set("missing_all", count(missing))
        .set("count", rows.len().to_string())
        .list("rows", rows)
        .list(
            "legend",
            sheet
                .codes
                .iter()
                .map(|code| {
                    let mut l = Data::default();
                    l.set("code", code.code.clone())
                        .set("number", code.number.clone())
                        .set("title", code.title.clone());
                    l
                })
                .collect(),
        );
    Ok((template, d))
}
