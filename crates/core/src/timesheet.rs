//! Табель робочого часу: режим роботи з датою дії, план за режимом, факт по днях
//! (коди форми № П-5) і відпрацьоване для нарахування зарплати.
//!
//! План обчислюється й не зберігається. Факт — лише те, що записано: план стає
//! фактом тільки за командою «заповнити з графіка» і лишається позначеним.

use crate::calendar::{self, Day};
use crate::meta;
use crate::orders;
use crate::salary::{empty, martial, parse_month, text, title, to_key, value, Src};
use crate::surcharge;
use crate::{check_date, date_ua, input, scaled};
use oblik_storage::rusqlite::{types::Value, Connection};
use oblik_storage::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    /// Відпрацьований час, що оплачується за тарифом.
    Work,
    /// Робота у вихідний чи святковий день: оплата окремо.
    Rest,
    /// Відрядження: оплата за середнім.
    Trip,
    Absence,
}

/// Позначення, номер, назва, вид, група підсумків форми П-5.
const CODES: &[(&str, &str, &str, Kind, &str)] = &[
    ("Р", "01", "Робота за графіком", Kind::Work, ""),
    ("РС", "02", "Неповний робочий день", Kind::Work, ""),
    (
        "РВ",
        "06",
        "Робота у вихідний чи святковий день",
        Kind::Rest,
        "",
    ),
    ("ВД", "07", "Відрядження", Kind::Trip, ""),
    (
        "В",
        "08",
        "Основна щорічна відпустка",
        Kind::Absence,
        "8-10",
    ),
    (
        "Д",
        "09",
        "Щорічна додаткова відпустка",
        Kind::Absence,
        "8-10",
    ),
    (
        "Ч",
        "10",
        "Додаткова відпустка постраждалим від аварії на ЧАЕС",
        Kind::Absence,
        "8-10",
    ),
    ("ТВ", "11", "Творча відпустка", Kind::Absence, "11-15,17,22"),
    (
        "Н",
        "12",
        "Додаткова відпустка у зв’язку з навчанням",
        Kind::Absence,
        "11-15,17,22",
    ),
    (
        "НБ",
        "13",
        "Відпустка без збереження зарплати у зв’язку з навчанням",
        Kind::Absence,
        "11-15,17,22",
    ),
    (
        "ДБ",
        "14",
        "Обов’язкова відпустка без збереження зарплати",
        Kind::Absence,
        "11-15,17,22",
    ),
    (
        "ДО",
        "15",
        "Додаткова відпустка працівникам з дітьми",
        Kind::Absence,
        "11-15,17,22",
    ),
    (
        "ВП",
        "16",
        "Відпустка у зв’язку з вагітністю, пологами, доглядом до 3 років",
        Kind::Absence,
        "16",
    ),
    (
        "ДД",
        "17",
        "Відпустка для догляду за дитиною до 6 років",
        Kind::Absence,
        "11-15,17,22",
    ),
    (
        "НА",
        "18",
        "Відпустка без збереження зарплати за згодою сторін",
        Kind::Absence,
        "18",
    ),
    (
        "БЗ",
        "19",
        "Інші відпустки без збереження зарплати",
        Kind::Absence,
        "19",
    ),
    (
        "НД",
        "20",
        "Неповний робочий день з ініціативи роботодавця",
        Kind::Absence,
        "20",
    ),
    (
        "НП",
        "21",
        "Тимчасове переведення на інше підприємство",
        Kind::Absence,
        "21",
    ),
    (
        "ІН",
        "22",
        "Інший невідпрацьований час",
        Kind::Absence,
        "11-15,17,22",
    ),
    ("П", "23", "Простій", Kind::Absence, "23"),
    ("ПР", "24", "Прогул", Kind::Absence, "24"),
    ("С", "25", "Страйк", Kind::Absence, "25"),
    (
        "ТН",
        "26",
        "Оплачувана тимчасова непрацездатність",
        Kind::Absence,
        "26-27",
    ),
    (
        "НН",
        "27",
        "Неоплачувана тимчасова непрацездатність",
        Kind::Absence,
        "26-27",
    ),
    (
        "НЗ",
        "28",
        "Неявка з нез’ясованих причин",
        Kind::Absence,
        "28-30",
    ),
    (
        "ІВ",
        "29",
        "Інші неявки за колективним договором",
        Kind::Absence,
        "28-30",
    ),
    ("І", "30", "Інші причини неявок", Kind::Absence, "28-30"),
];

fn kind_of(code: &str) -> Option<Kind> {
    CODES.iter().find(|c| c.0 == code).map(|c| c.3)
}

// ---------- режим роботи ----------

/// Режим роботи, чинний з дати `since`. Години — текстом («8», «7,2»).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Regime {
    pub since: String,
    /// `week` — за днями тижня, `cycle` — змінний: днів роботи / днів відпочинку.
    pub kind: String,
    /// Тиждень: сім значень з понеділка; цикл: одна тривалість зміни.
    pub hours: Vec<String>,
    pub work: u32,
    pub rest: u32,
    /// Підсумований облік: обліковий період у місяцях від початку року; 0 — звичайний облік.
    #[serde(default)]
    pub period: u32,
}

impl Default for Regime {
    /// П'ятиденний тиждень по 8 годин.
    fn default() -> Self {
        Regime {
            since: String::new(),
            kind: "week".into(),
            hours: ["8", "8", "8", "8", "8", "", ""]
                .iter()
                .map(|h| h.to_string())
                .collect(),
            work: 0,
            rest: 0,
            period: 0,
        }
    }
}

fn minutes(text: &str) -> Result<i64> {
    let hundredths = input::parse_scaled(text, 2)?;
    if !(0..=2400).contains(&hundredths) {
        return Err(Error(format!("Неправильна кількість годин: «{text}».")));
    }
    Ok((hundredths * 60 + 50) / 100)
}

/// Хвилини як години: «8», «7,2»; нуль — порожньо.
fn hours(minutes: i64) -> String {
    if minutes == 0 {
        return String::new();
    }
    let text = scaled((minutes * 100 + 30) / 60, 2);
    text.chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .trim_end_matches('0')
        .trim_end_matches(',')
        .to_string()
}

fn read_regimes(c: &Connection, employee: &[u8]) -> Result<Vec<Regime>> {
    Ok(c.prepare_cached(
        "SELECT since, kind, hours, work, rest, period FROM regime WHERE employee = ?1 ORDER BY since",
    )?
    .query_map([employee], |r| {
        Ok(Regime {
            since: r.get(0)?,
            kind: r.get(1)?,
            hours: r
                .get::<_, String>(2)?
                .split(';')
                .map(String::from)
                .collect(),
            work: r.get(3)?,
            rest: r.get(4)?,
            period: r.get(5)?,
        })
    })?
    .collect::<std::result::Result<_, _>>()?)
}

fn blob(key: &str) -> Result<Vec<u8>> {
    match value(key)? {
        Value::Blob(b) => Ok(b),
        _ => Err(Error("Виберіть працівника.".into())),
    }
}

/// Історія режимів працівника, найновіші перші. Без записів діє п'ятиденний тиждень.
pub fn regimes(c: &Connection, employee: &str) -> Result<Vec<Regime>> {
    let mut out = read_regimes(c, &blob(employee)?)?;
    out.reverse();
    Ok(out)
}

fn check_open(c: &Connection, date: &str) -> Result<()> {
    let lock = input::lock(c)?;
    if !date.is_empty() && !lock.is_empty() && date <= lock.as_str() {
        return Err(Error(format!(
            "Період по {} закритий для змін.",
            date_ua(&lock)
        )));
    }
    Ok(())
}

/// Додає режим «діє з» або виправляє наявний (`was` — його дата).
pub fn regime_save(c: &Connection, employee: &str, was: &str, regime: &Regime) -> Result<()> {
    let id = blob(employee)?;
    check_date(&regime.since)?;
    check_open(c, &regime.since)?;
    check_open(c, was)?;
    let cycle = regime.kind == "cycle";
    if !cycle && regime.kind != "week" {
        return Err(Error("Виберіть вид режиму.".into()));
    }
    if regime.hours.len() != if cycle { 1 } else { 7 } {
        return Err(Error("Вкажіть тривалість роботи.".into()));
    }
    let mut total = 0;
    for h in &regime.hours {
        total += minutes(h)?;
    }
    if total == 0 || (cycle && (regime.work == 0 || regime.work + regime.rest > 366)) {
        return Err(Error("Вкажіть тривалість роботи.".into()));
    }
    if ![0, 1, 2, 3, 4, 6, 12].contains(&regime.period) {
        return Err(Error(
            "Обліковий період: 0 (звичайний облік) або 1, 2, 3, 4, 6, 12 місяців.".into(),
        ));
    }
    let known = read_regimes(c, &id)?;
    if regime.since != was && known.iter().any(|r| r.since == regime.since) {
        return Err(Error(format!(
            "Запис із датою {} уже є.",
            date_ua(&regime.since)
        )));
    }
    let tx = c.unchecked_transaction()?;
    tx.execute(
        "DELETE FROM regime WHERE employee = ?1 AND since = ?2",
        (&id, was),
    )?;
    tx.execute(
        "INSERT INTO regime (employee, since, kind, hours, work, rest, period)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        (
            &id,
            &regime.since,
            &regime.kind,
            regime.hours.join(";"),
            if cycle { regime.work } else { 0 },
            if cycle { regime.rest } else { 0 },
            regime.period,
        ),
    )?;
    tx.commit()?;
    Ok(())
}

pub fn regime_delete(c: &Connection, employee: &str, since: &str) -> Result<()> {
    check_date(since)?;
    check_open(c, since)?;
    c.execute(
        "DELETE FROM regime WHERE employee = ?1 AND since = ?2",
        (blob(employee)?, since),
    )?;
    Ok(())
}

/// Номер дня від початку літочислення — для відліку циклу змін.
fn day_number(year: i32, month: u32, day: u32) -> i64 {
    let y = i64::from(year) - i64::from(month <= 2);
    let m = i64::from((month + 9) % 12);
    365 * y + y / 4 - y / 100 + y / 400 + (153 * m + 2) / 5 + i64::from(day) - 1
}

fn parts(date: &str) -> Option<(i32, u32, u32)> {
    Some((
        date.get(0..4)?.parse().ok()?,
        date.get(5..7)?.parse().ok()?,
        date.get(8..10)?.parse().ok()?,
    ))
}

/// Місяць для планування: календар закону та режими працівника.
struct Plan {
    year: i32,
    month: u32,
    days: u32,
    calendar: Vec<Day>,
    martial: calendar::Martial,
}

impl Plan {
    fn new(c: &Connection, year: i32, month: u32) -> Result<Self> {
        let days = calendar::days_in_month(year, month);
        let martial = martial(c)?;
        // для років без переліку свят — лише вихідні
        let calendar = calendar::month(year, month, &martial).unwrap_or_else(|| {
            (1..=days)
                .map(|d| {
                    if calendar::weekday(year, month, d) >= 5 {
                        Day::Rest
                    } else {
                        Day::Work
                    }
                })
                .collect()
        });
        Ok(Plan {
            year,
            month,
            days,
            calendar,
            martial,
        })
    }

    /// Робочий час дня за режимом, у хвилинах.
    fn minutes(&self, regimes: &[Regime], day: u32) -> i64 {
        let date = calendar::date(self.year, self.month, day);
        let standard = Regime::default();
        let regime = regimes
            .iter()
            .rev()
            .find(|r| r.since <= date)
            .unwrap_or(&standard);
        if regime.kind == "cycle" {
            let Some((y, m, d)) = parts(&regime.since) else {
                return 0;
            };
            let passed = day_number(self.year, self.month, day) - day_number(y, m, d);
            let length = i64::from(regime.work + regime.rest).max(1);
            // змінний графік свят не оминає
            return if passed.rem_euclid(length) < i64::from(regime.work) {
                regime.hours.first().map_or(0, |h| minutes(h).unwrap_or(0))
            } else {
                0
            };
        }
        let weekday = calendar::weekday(self.year, self.month, day) as usize;
        let planned = regime
            .hours
            .get(weekday)
            .map_or(0, |h| minutes(h).unwrap_or(0));
        let law = self.calendar[day as usize - 1];
        let holiday = (weekday < 5 && law == Day::Rest)
            || (calendar::holidays(self.year).contains(&(self.month, day))
                && !self.martial.covers(&date));
        match law {
            _ if holiday => 0,
            Day::Short => (planned - 60).max(0),
            _ => planned,
        }
    }
}

// ---------- тривалі відсутності ----------

/// Відсутність з `since` по `till` включно; `till` порожнє — без строку.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Leave {
    pub since: String,
    pub till: String,
    pub code: String,
    /// Наказ чи заява.
    pub basis: String,
    /// Наказ, з якого взято відсутність; 0 — введена в табелі.
    #[serde(default)]
    pub order: i64,
}

impl Leave {
    fn covers(&self, date: &str) -> bool {
        date >= self.since.as_str() && (self.till.is_empty() || date <= self.till.as_str())
    }
}

/// Відсутності: введені в табелі та за кадровими наказами.
pub(crate) fn read_leaves(c: &Connection, employee: &[u8]) -> Result<Vec<Leave>> {
    let mut out: Vec<Leave> = c
        .prepare_cached(
            "SELECT since, till, code, basis FROM absence WHERE employee = ?1 ORDER BY since",
        )?
        .query_map([employee], |r| {
            Ok(Leave {
                since: r.get(0)?,
                till: r.get(1)?,
                code: r.get(2)?,
                basis: r.get(3)?,
                order: 0,
            })
        })?
        .collect::<std::result::Result<_, _>>()?;
    let mut by_order = c.prepare_cached(
        "SELECT o.id, o.kind, o.number, o.date, i.since, i.till
         FROM hr_item i JOIN hr_order o ON o.id = i.order_id WHERE i.employee = ?1",
    )?;
    let mut rows = by_order.query([employee])?;
    while let Some(r) = rows.next()? {
        let Some(code) = orders::code(&r.get::<_, String>(1)?) else {
            continue;
        };
        out.push(Leave {
            since: r.get(4)?,
            till: r.get(5)?,
            code: code.into(),
            basis: format!(
                "Наказ № {} від {}",
                r.get::<_, String>(2)?,
                date_ua(&r.get::<_, String>(3)?)
            ),
            order: r.get(0)?,
        });
    }
    out.sort_by(|a, b| a.since.cmp(&b.since));
    Ok(out)
}

/// Тривалі відсутності працівника, найновіші перші.
pub fn leaves(c: &Connection, employee: &str) -> Result<Vec<Leave>> {
    let mut out = read_leaves(c, &blob(employee)?)?;
    out.reverse();
    Ok(out)
}

/// Дні по дату заборони не мають змінюватися.
fn check_closed(c: &Connection, before: Option<&Leave>, after: Option<&Leave>) -> Result<()> {
    let lock = input::lock(c)?;
    if lock.is_empty() {
        return Ok(());
    }
    // та частина проміжку, що лежить у закритому періоді
    let closed = |leave: Option<&Leave>| {
        leave.filter(|l| l.since <= lock).map(|l| {
            let till = if l.till.is_empty() || l.till > lock {
                lock.clone()
            } else {
                l.till.clone()
            };
            (l.since.clone(), till, l.code.clone())
        })
    };
    if closed(before) != closed(after) {
        return Err(Error(format!(
            "Період по {} закритий для змін.",
            date_ua(&lock)
        )));
    }
    Ok(())
}

/// Додає відсутність або виправляє наявну (`was` — дата її початку).
pub fn leave_save(c: &Connection, employee: &str, was: &str, leave: &Leave) -> Result<()> {
    let id = blob(employee)?;
    check_date(&leave.since)?;
    if !leave.till.is_empty() {
        check_date(&leave.till)?;
        if leave.till < leave.since {
            return Err(Error("Кінець строку має бути пізніше за початок.".into()));
        }
    }
    if !matches!(kind_of(&leave.code), Some(Kind::Absence | Kind::Trip)) {
        return Err(Error("Виберіть вид відсутності.".into()));
    }
    let known = read_leaves(c, &id)?;
    let old = known.iter().find(|l| l.order == 0 && l.since == was);
    let overlaps = known
        .iter()
        .filter(|l| l.order != 0 || l.since != was)
        .any(|l| {
            (l.till.is_empty() || leave.since <= l.till)
                && (leave.till.is_empty() || l.since <= leave.till)
        });
    if overlaps {
        return Err(Error("Цей строк перетинається з іншою відсутністю.".into()));
    }
    check_closed(c, old, Some(leave))?;
    let tx = c.unchecked_transaction()?;
    tx.execute(
        "DELETE FROM absence WHERE employee = ?1 AND since = ?2",
        (&id, was),
    )?;
    tx.execute(
        "INSERT INTO absence (employee, since, till, code, basis) VALUES (?1, ?2, ?3, ?4, ?5)",
        (
            &id,
            &leave.since,
            &leave.till,
            &leave.code,
            leave.basis.trim(),
        ),
    )?;
    // відмітки, перенесені з графіка, відсутність замінює; введені людиною лишаються
    tx.execute(
        "DELETE FROM timesheet WHERE employee = ?1 AND planned = 1 AND date >= ?2
             AND (?3 = '' OR date <= ?3)",
        (&id, &leave.since, &leave.till),
    )?;
    tx.commit()?;
    Ok(())
}

pub fn leave_delete(c: &Connection, employee: &str, since: &str) -> Result<()> {
    let id = blob(employee)?;
    let known = read_leaves(c, &id)?;
    check_closed(
        c,
        known.iter().find(|l| l.order == 0 && l.since == since),
        None,
    )?;
    c.execute(
        "DELETE FROM absence WHERE employee = ?1 AND since = ?2",
        (&id, since),
    )?;
    Ok(())
}

// ---------- табель місяця ----------

#[derive(Debug, Clone, Default)]
struct Fact {
    code: String,
    minutes: i64,
    night: i64,
    evening: i64,
    overtime: i64,
    planned: bool,
}

/// Факт працівника за дати місяця: число → запис.
fn facts(c: &Connection, employee: &[u8], month: &str) -> Result<BTreeMap<u32, Fact>> {
    Ok(c.prepare_cached(
        "SELECT date, code, minutes, night, evening, overtime, planned FROM timesheet
         WHERE employee = ?1 AND date >= ?2 AND date <= ?3",
    )?
    .query_map(
        (employee, format!("{month}-01"), format!("{month}-31")),
        |r| {
            let date: String = r.get(0)?;
            Ok((
                parts(&date).map_or(0, |p| p.2),
                Fact {
                    code: r.get(1)?,
                    minutes: r.get(2)?,
                    night: r.get(3)?,
                    evening: r.get(4)?,
                    overtime: r.get(5)?,
                    planned: r.get(6)?,
                },
            ))
        },
    )?
    .collect::<std::result::Result<_, _>>()?)
}

pub(crate) struct Member {
    pub id: Vec<u8>,
    pub name: String,
    pub department: String,
    pub position: String,
    from: u32,
    to: u32,
}

/// Працівники, які були в штаті хоч день місяця.
pub(crate) fn staff(c: &Connection, month: &str) -> Result<Vec<Member>> {
    let m = parse_month(month)?;
    if meta::table(c, "ТекущиеКадровыеДанныеСотрудников", None)?.is_none()
    {
        return Ok(Vec::new());
    }
    let current = Src::open(c, "ТекущиеКадровыеДанныеСотрудников", None)?;
    let rows: Vec<Vec<Value>> = c
        .prepare(&format!(
            "SELECT {}, {}, {}, {}, {} FROM t{}",
            current.t.sql("Сотрудник"),
            current.t.sql("ТекущееПодразделение"),
            current.t.sql("ТекущаяДолжность"),
            current.t.sql("ДатаПриема"),
            current.t.sql("ДатаУвольнения"),
            current.t.id
        ))?
        .query_map([], |r| (0..5).map(|i| r.get(i)).collect())?
        .collect::<std::result::Result<_, _>>()?;
    let dismissals = orders::dismissed(c)?;
    let moves = crate::moves::Moves::read(c)?;
    let mut out: Vec<Member> = Vec::new();
    for mut row in rows {
        let Value::Blob(id) = row[0].clone() else {
            continue;
        };
        let id = &id;
        let record = [("hired", row[3].clone()), ("fired", row[4].clone())]
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect();
        let hired = text(&record, "hired").get(..10).unwrap_or("");
        let fired = text(&record, "fired").get(..10).unwrap_or("");
        let fired = if fired < "1900" { "" } else { fired };
        // наказ про звільнення діє, навіть коли в перенесених даних його ще немає
        let fired = match dismissals.get(id) {
            Some(date) if fired.is_empty() || date.as_str() < fired => date.as_str(),
            _ => fired,
        };
        if hired < "1900"
            || hired > m.last.as_str()
            || (!fired.is_empty() && fired < m.first.as_str())
            || out.iter().any(|o| &o.id == id)
        {
            continue;
        }
        let job = moves.on(&row[0], &m.last);
        if let Some(department) = job.department {
            row[1] = Value::Blob(department);
        }
        if let Some(position) = job.position {
            row[2] = Value::Blob(position);
        }
        let day = |date: &str| parts(date).map_or(1, |p| p.2);
        out.push(Member {
            id: id.clone(),
            name: title(c, &row[0])?,
            department: title(c, &row[1])?,
            position: title(c, &row[2])?,
            from: if hired > m.first.as_str() {
                day(hired)
            } else {
                1
            },
            to: if !fired.is_empty() && fired < m.last.as_str() {
                day(fired)
            } else {
                m.days
            },
        });
    }
    out.sort_by_cached_key(|o| o.name.to_lowercase());
    Ok(out)
}

#[derive(Debug, Serialize)]
pub struct TimeCode {
    pub code: String,
    pub number: String,
    pub title: String,
    /// Для коду задаються години.
    pub timed: bool,
}

#[derive(Debug, Serialize)]
pub struct TimeCell {
    /// Підказки для перевірки до нарахування. Відміток не змінюють.
    pub checks: Vec<&'static str>,
    pub code: String,
    pub hours: String,
    pub night: String,
    pub evening: String,
    pub overtime: String,
    /// Перенесено з графіка, а не введено.
    pub planned: bool,
    /// Позначка тривалої відсутності.
    pub period: bool,
    /// Години за режимом; порожньо — вихідний.
    pub plan: String,
    /// Працівник у цей день не в штаті.
    pub out: bool,
}

#[derive(Debug, Serialize)]
pub struct Absence {
    pub group: String,
    pub days: u32,
}

#[derive(Debug, Serialize)]
pub struct TimeRow {
    pub employee: String,
    pub name: String,
    pub department: String,
    pub position: String,
    pub regime: Regime,
    pub days: Vec<TimeCell>,
    pub worked_days: u32,
    pub worked_hours: String,
    pub night: String,
    pub evening: String,
    pub overtime: String,
    pub rest_days: u32,
    pub plan_days: u32,
    pub plan_hours: String,
    /// Робочих днів за графіком без відмітки.
    pub missing: u32,
    pub absences: Vec<Absence>,
    /// Підсумований облік: надурочні з початку облікового періоду; порожньо — облік звичайний.
    pub period_overtime: String,
}

#[derive(Debug, Serialize)]
pub struct Timesheet {
    pub month: String,
    pub codes: Vec<TimeCode>,
    /// За законом: `work`, `short`, `rest`.
    pub calendar: Vec<&'static str>,
    pub rows: Vec<TimeRow>,
}

fn conflicting(fact: &Fact, leave: Option<&Leave>, norm: i64) -> bool {
    leave.is_some_and(|l| l.code != fact.code) || (fact.planned && fact.minutes != norm)
}

fn row(c: &Connection, plan: &Plan, month: &str, member: &Member) -> Result<TimeRow> {
    let regimes = read_regimes(c, &member.id)?;
    let facts = facts(c, &member.id, month)?;
    let leaves = read_leaves(c, &member.id)?;
    let mut out = TimeRow {
        employee: to_key(&Value::Blob(member.id.clone())),
        name: member.name.clone(),
        department: member.department.clone(),
        position: member.position.clone(),
        regime: regimes
            .iter()
            .rev()
            .find(|r| r.since <= calendar::date(plan.year, plan.month, plan.days))
            .cloned()
            .unwrap_or_default(),
        days: Vec::new(),
        worked_days: 0,
        worked_hours: String::new(),
        night: String::new(),
        evening: String::new(),
        overtime: String::new(),
        rest_days: 0,
        plan_days: 0,
        plan_hours: String::new(),
        missing: 0,
        absences: Vec::new(),
        period_overtime: String::new(),
    };
    let (mut worked, mut night, mut evening, mut overtime, mut planned) = (0, 0, 0, 0, 0);
    for day in 1..=plan.days {
        let employed = (member.from..=member.to).contains(&day);
        let norm = if employed {
            plan.minutes(&regimes, day)
        } else {
            0
        };
        let date = calendar::date(plan.year, plan.month, day);
        let leave = leaves.iter().find(|l| employed && l.covers(&date));
        let mark = facts.get(&day);
        if norm > 0 {
            out.plan_days += 1;
            planned += norm;
            if mark.is_none() && leave.is_none() {
                out.missing += 1;
            }
        }
        // введена відмітка має перевагу над проміжком
        let period = mark.is_none() && leave.is_some();
        let fact = match (mark, leave) {
            (Some(mark), _) => mark.clone(),
            (None, Some(leave)) => Fact {
                code: leave.code.clone(),
                ..Fact::default()
            },
            (None, None) => Fact::default(),
        };
        match kind_of(&fact.code) {
            Some(Kind::Work) => {
                out.worked_days += 1;
                worked += fact.minutes;
            }
            Some(Kind::Rest) => {
                out.rest_days += 1;
                worked += fact.minutes;
            }
            Some(_) => {
                let group = CODES.iter().find(|c| c.0 == fact.code).map_or("", |c| c.4);
                let group = if group.is_empty() { &fact.code } else { group };
                match out.absences.iter_mut().find(|a| a.group == group) {
                    Some(a) => a.days += 1,
                    None => out.absences.push(Absence {
                        group: group.into(),
                        days: 1,
                    }),
                }
            }
            None => {}
        }
        night += fact.night;
        evening += fact.evening;
        overtime += fact.overtime;
        // Приклад: людина вручну ввела 6 годин, а потім з наказу на той
        // самий день прийшла відпустка. Зберігаємо введену відмітку і
        // показуємо обидві причини для звірки. Остаточне рішення приймає
        // відповідальна особа за первинними документами.
        let mut checks = Vec::new();
        if !employed && mark.is_some() {
            checks.push("Відмітка поза періодом роботи");
        }
        if employed && leaves.iter().filter(|l| l.covers(&date)).nth(1).is_some() {
            checks.push("Перетин відсутностей");
        }
        if mark.is_none() && leave.is_none() && norm > 0 {
            checks.push("Немає відмітки за робочий день");
        }
        if let Some(f) = mark {
            if leave.is_some_and(|l| l.code != f.code) {
                checks.push("Відмітка суперечить відсутності");
            }
            if employed && f.planned && f.minutes != norm {
                checks.push("Графік змінився після заповнення");
            }
            if employed && !f.planned && kind_of(&f.code) == Some(Kind::Work) && f.minutes != norm {
                checks.push("Робочі години відрізняються від плану");
            }
        }
        out.days.push(TimeCell {
            checks,
            code: fact.code,
            hours: hours(fact.minutes),
            night: hours(fact.night),
            evening: hours(fact.evening),
            overtime: hours(fact.overtime),
            planned: fact.planned,
            period,
            plan: hours(norm),
            out: !employed,
        });
    }
    out.worked_hours = hours(worked);
    out.night = hours(night);
    out.evening = hours(evening);
    out.overtime = hours(overtime);
    out.plan_hours = hours(planned);
    if out.regime.period > 0 {
        let over = period_over(
            c,
            &member.id,
            &regimes,
            &leaves,
            (plan.year, plan.month),
            out.regime.period,
        )?;
        out.period_overtime = hours(over);
    }
    Ok(out)
}

/// Підсумований облік: надурочні (хв) від початку облікового періоду до кінця `month`.
/// Норма — за режимом, без днів відсутності; рахується від першого дня з відміткою
/// чи відсутністю в періоді, тож ранішого прийняття на роботу не вигадує.
fn period_over(
    c: &Connection,
    id: &[u8],
    regimes: &[Regime],
    leaves: &[Leave],
    (year, month): (i32, u32),
    period: u32,
) -> Result<i64> {
    let (mut norm, mut absent, mut worked, mut started) = (0, 0, 0, false);
    for m in ((month - 1) / period * period + 1)..=month {
        let plan = Plan::new(c, year, m)?;
        let facts = facts(c, id, &format!("{year:04}-{m:02}"))?;
        for day in 1..=plan.days {
            let date = calendar::date(year, m, day);
            let leave = leaves.iter().find(|l| l.covers(&date));
            let fact = facts.get(&day);
            started |= fact.is_some() || leave.is_some();
            if !started {
                continue;
            }
            let day_norm = plan.minutes(regimes, day);
            norm += day_norm;
            let code = fact
                .map(|f| f.code.as_str())
                .or(leave.map(|l| l.code.as_str()));
            match code.and_then(kind_of) {
                Some(Kind::Absence) => absent += day_norm,
                Some(_) => worked += fact.map_or(0, |f| f.minutes),
                None => {}
            }
        }
    }
    Ok(surcharge::period_overtime(norm, absent, worked))
}

/// Табель місяця `РРРР-ММ`.
pub fn timesheet(c: &Connection, month: &str) -> Result<Timesheet> {
    let m = parse_month(month)?;
    let plan = Plan::new(c, m.year, m.month)?;
    let mut rows = Vec::new();
    for member in staff(c, month)? {
        rows.push(row(c, &plan, month, &member)?);
    }
    Ok(Timesheet {
        month: month.into(),
        codes: CODES
            .iter()
            .map(|(code, number, title, kind, _)| TimeCode {
                code: (*code).into(),
                number: (*number).into(),
                title: (*title).into(),
                timed: *kind != Kind::Absence,
            })
            .collect(),
        calendar: plan
            .calendar
            .iter()
            .map(|d| match d {
                Day::Work => "work",
                Day::Short => "short",
                Day::Rest => "rest",
            })
            .collect(),
        rows,
    })
}

/// Відмітка дня; порожній код прибирає її.
#[derive(Debug, Deserialize)]
pub struct Mark {
    pub employee: String,
    pub date: String,
    pub code: String,
    pub hours: String,
    pub night: String,
    pub evening: String,
    pub overtime: String,
}

pub fn timesheet_mark(c: &Connection, mark: &Mark) -> Result<()> {
    let id = blob(&mark.employee)?;
    check_date(&mark.date)?;
    check_open(c, &mark.date)?;
    if mark.code.is_empty() {
        c.execute(
            "DELETE FROM timesheet WHERE employee = ?1 AND date = ?2",
            (&id, &mark.date),
        )?;
        return Ok(());
    }
    let kind = kind_of(&mark.code).ok_or_else(|| Error("Невідомий код табеля.".into()))?;
    let (mut worked, night, evening, overtime) = (
        minutes(&mark.hours)?,
        minutes(&mark.night)?,
        minutes(&mark.evening)?,
        minutes(&mark.overtime)?,
    );
    if kind == Kind::Absence {
        worked = 0;
    } else if worked == 0 {
        // без годин — за графіком дня
        let (y, m, d) = parts(&mark.date).ok_or_else(|| Error("Вкажіть дати періоду.".into()))?;
        worked = Plan::new(c, y, m)?.minutes(&read_regimes(c, &id)?, d);
        if worked == 0 && kind != Kind::Trip {
            return Err(Error("Вкажіть кількість годин.".into()));
        }
    }
    if night > worked || evening > worked || overtime > worked {
        return Err(Error(
            "Нічних, вечірніх чи надурочних годин більше, ніж відпрацьованих.".into(),
        ));
    }
    c.execute(
        "INSERT OR REPLACE INTO timesheet
         (employee, date, code, minutes, night, evening, overtime, planned)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 0)",
        (
            &id, &mark.date, &mark.code, worked, night, evening, overtime,
        ),
    )?;
    Ok(())
}

/// Переносить графік у факт для робочих днів без відмітки. Наявні відмітки не чіпає.
/// `employee` порожній — для всіх. Повертає кількість доданих відміток.
pub fn timesheet_fill(c: &Connection, month: &str, employee: &str) -> Result<usize> {
    let m = parse_month(month)?;
    let plan = Plan::new(c, m.year, m.month)?;
    let tx = c.unchecked_transaction()?;
    let lock = input::lock(&tx)?;
    let mut added = 0;
    for member in staff(&tx, month)? {
        if !employee.is_empty() && blob(employee)? != member.id {
            continue;
        }
        let regimes = read_regimes(&tx, &member.id)?;
        let leaves = read_leaves(&tx, &member.id)?;
        for day in member.from..=member.to {
            let date = calendar::date(m.year, m.month, day);
            let norm = plan.minutes(&regimes, day);
            if norm == 0
                || (!lock.is_empty() && date <= lock)
                || leaves.iter().any(|l| l.covers(&date))
            {
                continue;
            }
            added += tx.execute(
                "INSERT OR IGNORE INTO timesheet
                 (employee, date, code, minutes, night, evening, overtime, planned)
                 VALUES (?1, ?2, 'Р', ?3, 0, 0, 0, 1)",
                (&member.id, &date, norm),
            )?;
        }
    }
    tx.commit()?;
    Ok(added)
}

// ---------- для зарплати ----------

/// Відпрацьоване за табелем за дні `from..=to` місяця.
pub(crate) struct Worked {
    pub days: u32,
    pub hours: u32,
    /// Відпрацьовано все, що передбачав графік.
    pub whole: bool,
    /// Відмітки, які оплачуються окремо від тарифу.
    pub extra: bool,
    /// Графік — звичайний п’ятиденний тиждень.
    pub standard: bool,
    /// Частину робочих днів без відмітки взято з графіка.
    pub assumed: bool,
    pub conflict: bool,
    /// Нічні, вечірні й надурочні хвилини.
    pub night: i64,
    pub evening: i64,
    pub overtime: i64,
}

pub(crate) enum Sheet {
    /// За ці дні немає ні відміток, ні відсутностей.
    Empty,
    /// Є відмітки, але не на всі робочі дні графіка.
    Partial,
    Full(Worked),
}

/// Коли є тривала відсутність, дні поза нею без відмітки вважаються відпрацьованими
/// за графіком: інакше оплату довелося б брати з календаря разом із відсутністю.
pub(crate) fn worked(
    c: &Connection,
    employee: &Value,
    year: i32,
    month: u32,
    from: u32,
    to: u32,
) -> Result<Sheet> {
    let Value::Blob(id) = employee else {
        return Ok(Sheet::Empty);
    };
    if empty(employee) {
        return Ok(Sheet::Empty);
    }
    let facts = facts(c, id, &format!("{year:04}-{month:02}"))?;
    let leaves = read_leaves(c, id)?;
    let leave = |day: u32| {
        let date = calendar::date(year, month, day);
        leaves.iter().find(|l| l.covers(&date))
    };
    let away = (from..=to).any(|day| leave(day).is_some());
    let marked = facts.range(from..=to).next().is_some();
    if !marked && !away {
        return Ok(Sheet::Empty);
    }
    let plan = Plan::new(c, year, month)?;
    let regimes = read_regimes(c, id)?;
    let (mut days, mut total, mut missed, mut extra, mut assumed) = (0, 0, false, false, false);
    let (mut night, mut evening, mut overtime) = (0, 0, 0);
    let mut conflict = false;
    for day in from..=to {
        let norm = plan.minutes(&regimes, day);
        let date = calendar::date(year, month, day);
        conflict |= leaves.iter().filter(|l| l.covers(&date)).nth(1).is_some();
        if let Some(f) = facts.get(&day) {
            conflict |= conflicting(f, leave(day), norm);
        }
        let (code, worked, supplement) = match (facts.get(&day), leave(day)) {
            (Some(f), _) => (
                f.code.as_str(),
                f.minutes,
                f.night > 0 || f.evening > 0 || f.overtime > 0,
            ),
            (None, Some(l)) => (l.code.as_str(), 0, false),
            (None, None) if norm == 0 => continue,
            (None, None) if away => {
                // За наявності тривалої відсутності решту робочих днів
                // розрахунок бере з графіка. Попереджаємо навіть тоді,
                // коли за місяць немає жодної ручної відмітки.
                assumed = true;
                ("Р", norm, false)
            }
            (None, None) => return Ok(Sheet::Partial),
        };
        extra |= supplement;
        if let Some(f) = facts.get(&day) {
            night += f.night;
            evening += f.evening;
            overtime += f.overtime;
        }
        match kind_of(code) {
            Some(Kind::Work) => {
                days += 1;
                total += worked;
                missed |= worked < norm;
            }
            kind => {
                extra |= kind != Some(Kind::Absence) || matches!(code, "В" | "ТН");
                missed |= norm > 0;
            }
        }
    }
    Ok(Sheet::Full(Worked {
        days,
        hours: u32::try_from((total + 30) / 60).unwrap_or(0),
        whole: !missed,
        extra,
        standard: regimes
            .iter()
            .all(|r| r.kind == Regime::default().kind && r.hours == Regime::default().hours),
        assumed,
        conflict,
        night,
        evening,
        overtime,
    }))
}
