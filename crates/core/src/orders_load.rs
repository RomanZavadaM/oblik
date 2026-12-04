//! Завантаження кадрових наказів із таблиці — для наказів, виданих поза програмою.
//!
//! Таблиця — текст із роздільником `;`, перший рядок — назви граф:
//! `вид;номер;дата;працівник;з;по;підстава`. Вид: `unpaid`, `annual`, `military`, `dismiss`.
//! Рядки з тими самими видом, номером і датою складають один наказ.

use crate::orders::{self, Order, OrderItem};
use crate::salary::{get, text, to_key, Src};
use crate::{check_date, date_ua, meta, order_save, Skipped};
use oblik_storage::rusqlite::{types::Value, Connection};
use oblik_storage::{Error, Result};
use serde::Serialize;
use std::collections::BTreeMap;

const HEADER: &str = "вид;номер;дата;працівник;з;по;підстава";
const NOBODY: &str = "Немає такого працівника: перевірте написання імені.";
const NOT_THEN: &str = "На цю дату ця особа не працювала за даними бази.";
const BAD_LINE: &str = "Рядок не розібрано: перевірте вид і дати.";

#[derive(Debug, Default, Serialize)]
pub struct Loaded {
    /// Записано наказів.
    pub orders: usize,
    /// Наказів чи звільнень, які вже є.
    pub known: usize,
    pub skipped: Vec<Skipped>,
}

/// Кадровий запис: співробітник, прийнятий, звільнений (порожньо — працює).
struct Record {
    employee: Vec<u8>,
    hired: String,
    fired: String,
}

fn normal(name: &str) -> String {
    name.replace(['’', 'ʼ', '`'], "'")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn day(t: &str) -> String {
    let day = t.get(..10).unwrap_or("");
    if day < "1900" {
        String::new()
    } else {
        day.to_string()
    }
}

/// `01.11.2026` або `2026-11-01`; порожнє лишається порожнім.
fn date(t: &str) -> Option<String> {
    let t = t.trim();
    if t.is_empty() {
        return Some(String::new());
    }
    let parts: Vec<&str> = t.split('.').collect();
    let iso = match parts[..] {
        [d, m, y] => format!("{y}-{m:0>2}-{d:0>2}"),
        _ => t.to_string(),
    };
    check_date(&iso).ok().map(|()| iso)
}

/// Ім’я → особа → її кадрові записи.
type People = BTreeMap<String, BTreeMap<Vec<u8>, Vec<Record>>>;

/// Особи бази за повним ім’ям: усі їхні кадрові записи.
fn people(c: &Connection) -> Result<People> {
    let mut out = People::new();
    let current_name = "ТекущиеКадровыеДанныеСотрудников";
    if meta::table(c, "Сотрудники", None)?.is_none()
        || meta::table(c, current_name, None)?.is_none()
    {
        return Ok(out);
    }
    let employees = Src::open(c, "Сотрудники", None)?;
    let current = Src::open(c, current_name, None)?;
    let ids: Vec<Value> = c
        .prepare(&format!(
            "SELECT DISTINCT {} FROM t{}",
            current.t.sql("Сотрудник"),
            current.t.id
        ))?
        .query_map([], |r| r.get(0))?
        .collect::<std::result::Result<_, _>>()?;
    for id in ids {
        let Value::Blob(employee) = &id else { continue };
        let job = current.one(c, "Сотрудник", &id)?;
        let person = get(&employees.one(c, "ID", &id)?, "ФизическоеЛицо");
        let Value::Blob(person_id) = &person else {
            continue;
        };
        let mut names = vec![
            crate::salary::title(c, &person)?,
            crate::salary::title(c, &id)?,
        ];
        names.dedup();
        for name in names {
            let records = out
                .entry(normal(&name))
                .or_default()
                .entry(person_id.clone())
                .or_default();
            if records.iter().all(|r| &r.employee != employee) {
                records.push(Record {
                    employee: employee.clone(),
                    hired: day(text(&job, "ДатаПриема")),
                    fired: day(text(&job, "ДатаУвольнения")),
                });
            }
        }
    }
    Ok(out)
}

enum Found<'a> {
    Record(&'a Record),
    /// Звільнення вже є в даних.
    Known,
    Nobody,
}

fn near(a: &str, b: &str) -> bool {
    let number = |t: &str| -> i64 {
        let part = |r: std::ops::Range<usize>| t.get(r).and_then(|p| p.parse::<i64>().ok());
        match (part(0..4), part(5..7), part(8..10)) {
            (Some(y), Some(m), Some(d)) => y * 372 + m * 31 + d,
            _ => i64::MIN / 2,
        }
    };
    (number(a) - number(b)).abs() <= 3
}

fn choose<'a>(records: &'a [Record], kind: &str, since: &str) -> Found<'a> {
    let dismissal = kind == orders::DISMISS;
    if dismissal
        && records
            .iter()
            .any(|r| !r.fired.is_empty() && near(&r.fired, since))
    {
        return Found::Known;
    }
    records
        .iter()
        .filter(|r| {
            r.hired.as_str() <= since
                // звільнення не повинно зачепити того, кого прийняли того самого дня
                && (!dismissal || r.hired.as_str() < since)
                && (r.fired.is_empty() || r.fired.as_str() >= since)
        })
        .max_by(|a, b| a.hired.cmp(&b.hired))
        .map_or(Found::Nobody, Found::Record)
}

pub fn orders_load(c: &Connection, table: &str) -> Result<Loaded> {
    let mut lines = table.trim_start_matches('\u{feff}').lines();
    if normal(lines.next().unwrap_or_default()) != HEADER {
        return Err(Error(
            "Перший рядок таблиці має бути: вид;номер;дата;працівник;з;по;підстава".into(),
        ));
    }
    let people = people(c)?;
    let mut report = Loaded::default();
    let mut groups: BTreeMap<(String, String, String), Order> = BTreeMap::new();
    for line in lines.filter(|l| !l.trim().is_empty()) {
        let cells: Vec<&str> = line.split(';').map(str::trim).collect();
        let skip = |report: &mut Loaded, why: &str| {
            report.skipped.push(Skipped {
                what: cells.join(" "),
                why: why.into(),
            })
        };
        let [kind, number, issued, name, since, till, basis] = cells[..] else {
            skip(&mut report, BAD_LINE);
            continue;
        };
        let known_kind = [
            orders::UNPAID,
            orders::ANNUAL,
            orders::MILITARY,
            orders::DISMISS,
        ]
        .contains(&kind);
        let (Some(issued), Some(since), Some(till)) = (date(issued), date(since), date(till))
        else {
            skip(&mut report, BAD_LINE);
            continue;
        };
        if !known_kind || issued.is_empty() || since.is_empty() || number.is_empty() {
            skip(&mut report, BAD_LINE);
            continue;
        }
        let what = format!("№ {number} ({}) {name}", date_ua(&issued));
        let lost = |report: &mut Loaded, why: &str| {
            report.skipped.push(Skipped {
                what: what.clone(),
                why: why.into(),
            })
        };
        let there: i64 = c.query_row(
            "SELECT count(*) FROM hr_order WHERE kind = ?1 AND number = ?2 AND date = ?3",
            [kind, number, &issued],
            |r| r.get(0),
        )?;
        if there > 0 {
            report.known += 1;
            continue;
        }
        // тезки: без додаткових ознак не вгадуємо
        let records = match people.get(&normal(name)) {
            Some(found) if found.len() == 1 => found.values().next().map_or(&[][..], |r| r),
            _ => {
                lost(&mut report, NOBODY);
                continue;
            }
        };
        let record = match choose(records, kind, &since) {
            Found::Record(r) => r,
            Found::Known => {
                report.known += 1;
                continue;
            }
            Found::Nobody => {
                lost(&mut report, NOT_THEN);
                continue;
            }
        };
        let order = groups
            .entry((issued.clone(), number.to_string(), kind.to_string()))
            .or_insert_with(|| Order {
                kind: kind.into(),
                number: number.into(),
                date: issued.clone(),
                basis: basis.into(),
                ..Order::default()
            });
        order.items.push(OrderItem {
            employee: to_key(&Value::Blob(record.employee.clone())),
            since,
            till,
            ..OrderItem::default()
        });
    }
    // за датами наказів: перетини дістаються пізнішим
    for ((issued, number, _), order) in groups {
        match order_save(c, &order) {
            Ok(_) => report.orders += 1,
            Err(e) => report.skipped.push(Skipped {
                what: format!("№ {number} ({})", date_ua(&issued)),
                why: e.0,
            }),
        }
    }
    Ok(report)
}
