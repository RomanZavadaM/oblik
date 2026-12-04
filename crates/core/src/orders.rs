//! Кадрові накази: відпустки, увільнення на військову службу, звільнення.
//!
//! Наказ — єдине джерело того, що в ньому написано: табель і нарахування зарплати
//! читають проміжки відсутності та дати звільнення прямо з наказів.

use crate::salary::{self, title, to_key, value, Src};
use crate::{calendar, check_date, date_ua, hire, input, meta, timesheet};
use oblik_storage::rusqlite::{types::Value, Connection, OptionalExtension};
use oblik_storage::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub(crate) const UNPAID: &str = "unpaid";
pub(crate) const ANNUAL: &str = "annual";
pub(crate) const MILITARY: &str = "military";
pub(crate) const DISMISS: &str = "dismiss";
pub(crate) const HIRE: &str = "hire";
pub(crate) const TRANSFER: &str = "transfer";

#[derive(Debug, Default, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct OrderItem {
    pub employee: String,
    /// Лише для показу.
    pub name: String,
    /// Перший день відсутності або останній день роботи при звільненні.
    pub since: String,
    /// Порожньо — без строку.
    pub till: String,
    // далі — лише для прийняття на роботу
    /// Фізична особа з довідника; порожньо — нова, за `name`.
    pub person: String,
    /// Особу створено цим наказом.
    pub new_person: bool,
    pub tax_code: String,
    pub birth: String,
    pub position: String,
    pub department: String,
    pub salary: String,
    /// Працівник уже заведений у 1С: наказ лише фіксує прийняття.
    pub linked: bool,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Order {
    /// 0 — ще не записаний.
    pub id: i64,
    pub kind: String,
    pub number: String,
    pub date: String,
    /// Підстава звільнення (стаття закону).
    pub ground: String,
    /// Заява, повістка тощо.
    pub basis: String,
    pub items: Vec<OrderItem>,
}

#[derive(Debug, Serialize)]
pub struct OrderRow {
    pub id: i64,
    pub kind: String,
    pub number: String,
    pub date: String,
    pub people: Vec<String>,
    pub since: String,
    pub till: String,
}

#[derive(Debug, Serialize)]
pub struct OrderList {
    pub years: Vec<String>,
    pub rows: Vec<OrderRow>,
}

#[derive(Debug, Serialize)]
pub struct OrderChoices {
    pub positions: Vec<String>,
    /// (ключ, назва)
    pub departments: Vec<(String, String)>,
}

#[derive(Debug, Serialize)]
pub struct Person {
    pub employee: String,
    pub name: String,
    pub position: String,
}

/// Позначення табеля для відсутності за наказом.
pub(crate) fn code(kind: &str) -> Option<&'static str> {
    match kind {
        UNPAID => Some("НА"),
        ANNUAL => Some("В"),
        MILITARY => Some("ІН"),
        _ => None,
    }
}

/// Дати звільнення за наказами.
pub(crate) fn dismissed(c: &Connection) -> Result<BTreeMap<Vec<u8>, String>> {
    Ok(c.prepare_cached(
        "SELECT i.employee, min(i.since) FROM hr_item i JOIN hr_order o ON o.id = i.order_id
         WHERE o.kind = 'dismiss' GROUP BY i.employee",
    )?
    .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
    .collect::<std::result::Result<_, _>>()?)
}

fn read(c: &Connection, id: i64) -> Result<Option<Order>> {
    let head = c
        .query_row(
            "SELECT kind, number, date, ground, basis FROM hr_order WHERE id = ?1",
            [id],
            |r| {
                Ok(Order {
                    id,
                    kind: r.get(0)?,
                    number: r.get(1)?,
                    date: r.get(2)?,
                    ground: r.get(3)?,
                    basis: r.get(4)?,
                    items: Vec::new(),
                })
            },
        )
        .optional()?;
    let Some(mut order) = head else {
        return Ok(None);
    };
    let mut q = c.prepare_cached(
        "SELECT employee, since, till, person, new_person, full_name, tax_code, birth,
                position, department, salary, linked
         FROM hr_item WHERE order_id = ?1 ORDER BY line",
    )?;
    let mut rows = q.query([id])?;
    while let Some(r) = rows.next()? {
        let employee = Value::Blob(r.get(0)?);
        let full: String = r.get(5)?;
        order.items.push(OrderItem {
            name: if full.is_empty() {
                title(c, &employee)?
            } else {
                full
            },
            employee: to_key(&employee),
            since: r.get(1)?,
            till: r.get(2)?,
            person: to_key(&r.get(3)?),
            new_person: r.get(4)?,
            tax_code: r.get(6)?,
            birth: r.get(7)?,
            position: r.get(8)?,
            department: to_key(&r.get(9)?),
            salary: r.get(10)?,
            linked: r.get(11)?,
        });
    }
    Ok(Some(order))
}

pub fn order(c: &Connection, id: i64) -> Result<Order> {
    read(c, id)?.ok_or_else(|| Error("Наказ не знайдено.".into()))
}

/// Накази за рік (порожній рік — останній із наявних).
pub fn orders(c: &Connection, year: &str) -> Result<OrderList> {
    let years: Vec<String> = c
        .prepare("SELECT DISTINCT substr(date, 1, 4) FROM hr_order ORDER BY 1 DESC")?
        .query_map([], |r| r.get(0))?
        .collect::<std::result::Result<_, _>>()?;
    let year = if year.is_empty() {
        years.first().cloned().unwrap_or_default()
    } else {
        year.to_string()
    };
    let ids: Vec<i64> = c
        .prepare(
            "SELECT id FROM hr_order WHERE substr(date, 1, 4) = ?1
             ORDER BY date DESC, CAST(number AS INTEGER) DESC, id DESC",
        )?
        .query_map([&year], |r| r.get(0))?
        .collect::<std::result::Result<_, _>>()?;
    let mut rows = Vec::new();
    for id in ids {
        let o = order(c, id)?;
        let since = o.items.iter().map(|i| i.since.clone()).min();
        // хоч один рядок без кінця — увесь наказ без строку
        let till = if o.items.iter().any(|i| i.till.is_empty()) {
            None
        } else {
            o.items.iter().map(|i| i.till.clone()).max()
        };
        rows.push(OrderRow {
            id,
            kind: o.kind,
            number: o.number,
            date: o.date,
            people: o.items.into_iter().map(|i| i.name).collect(),
            since: since.unwrap_or_default(),
            till: till.unwrap_or_default(),
        });
    }
    Ok(OrderList { years, rows })
}

/// Працівники, які були в штаті в місяці дати.
pub fn order_people(c: &Connection, date: &str) -> Result<Vec<Person>> {
    check_date(date)?;
    Ok(timesheet::staff(c, &date[..7])?
        .into_iter()
        .map(|m| Person {
            employee: to_key(&Value::Blob(m.id)),
            name: m.name,
            position: m.position,
        })
        .collect())
}

/// Посади та підрозділи для прийняття на роботу.
pub fn order_choices(c: &Connection) -> Result<OrderChoices> {
    let list = |name: &str| -> Result<Vec<(String, String)>> {
        let Some(t) = meta::table(c, name, None)? else {
            return Ok(Vec::new());
        };
        let rows: Vec<(Value, String)> = c
            .prepare(&format!(
                "SELECT {}, coalesce({}, '') FROM t{} ORDER BY 2",
                t.sql("ID"),
                t.sql("Description"),
                t.id
            ))?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<std::result::Result<_, _>>()?;
        Ok(rows
            .into_iter()
            .map(|(id, name)| (to_key(&id), name))
            .collect())
    };
    Ok(OrderChoices {
        positions: list("Должности")?.into_iter().map(|p| p.1).collect(),
        departments: list("ПодразделенияОрганизаций")?,
    })
}

/// Наступний номер у році дати.
pub fn order_number(c: &Connection, date: &str) -> Result<String> {
    check_date(date)?;
    let last: i64 = c.query_row(
        "SELECT coalesce(max(CAST(number AS INTEGER)), 0) FROM hr_order
         WHERE substr(date, 1, 4) = ?1",
        [&date[..4]],
        |r| r.get(0),
    )?;
    Ok((last + 1).to_string())
}

/// Що з наказу припадає на закритий період.
fn closed(o: Option<&Order>, lock: &str) -> Vec<(String, String, String, String, String)> {
    let Some(o) = o else {
        return Vec::new();
    };
    let mut out: Vec<_> = o
        .items
        .iter()
        .filter(|i| i.since.as_str() <= lock)
        .map(|i| {
            let till = if i.till.is_empty() || i.till.as_str() > lock {
                lock.to_string()
            } else {
                i.till.clone()
            };
            // для переведення важить і те, що саме змінено
            let terms = format!("{}|{}|{}", i.position, i.department, i.salary);
            let terms = if o.kind == TRANSFER {
                terms
            } else {
                String::new()
            };
            (
                o.kind.clone(),
                i.employee.clone(),
                i.since.clone(),
                till,
                terms,
            )
        })
        .collect();
    out.sort();
    out
}

fn check_closed(c: &Connection, before: Option<&Order>, after: Option<&Order>) -> Result<()> {
    let lock = input::lock(c)?;
    if !lock.is_empty() && closed(before, &lock) != closed(after, &lock) {
        return Err(Error(format!(
            "Період по {} закритий для змін.",
            date_ua(&lock)
        )));
    }
    Ok(())
}

fn check(c: &Connection, o: &Order) -> Result<()> {
    if o.kind != DISMISS && o.kind != HIRE && o.kind != TRANSFER && code(&o.kind).is_none() {
        return Err(Error("Виберіть вид наказу.".into()));
    }
    check_date(&o.date)?;
    if o.number.trim().is_empty() {
        return Err(Error("Вкажіть номер наказу.".into()));
    }
    if o.items.is_empty() {
        return Err(Error("Додайте хоча б одного працівника.".into()));
    }
    if o.kind == HIRE {
        for (n, item) in o.items.iter().enumerate() {
            hire::check(c, item)?;
            let same = o.items[..n].iter().any(|x| {
                (!item.tax_code.is_empty() && x.tax_code == item.tax_code)
                    || (!item.person.is_empty() && x.person == item.person)
            });
            if same {
                return Err(Error("Ця особа вже є в наказі.".into()));
            }
        }
        return Ok(());
    }
    if o.kind == TRANSFER {
        return check_transfer(c, o);
    }
    let dismissals = dismissed(c)?;
    for (n, item) in o.items.iter().enumerate() {
        let Value::Blob(employee) = value(&item.employee)? else {
            return Err(Error("Виберіть працівника.".into()));
        };
        check_date(&item.since)?;
        if !item.till.is_empty() {
            check_date(&item.till)?;
            if item.till < item.since {
                return Err(Error("Кінець строку має бути пізніше за початок.".into()));
            }
        }
        if o.kind == ANNUAL && item.till.is_empty() {
            return Err(Error(
                "Для щорічної відпустки вкажіть кінець строку.".into(),
            ));
        }
        let name = title(c, &Value::Blob(employee.clone()))?;
        let twice = o.items[..n].iter().any(|other| {
            other.employee == item.employee
                && (o.kind == DISMISS
                    || ((other.till.is_empty() || item.since <= other.till)
                        && (item.till.is_empty() || other.since <= item.till)))
        });
        let taken = if o.kind == DISMISS {
            // інший наказ про звільнення тієї самої людини
            dismissals.contains_key(&employee)
                && c.query_row(
                    "SELECT count(*) FROM hr_item i JOIN hr_order x ON x.id = i.order_id
                     WHERE x.kind = 'dismiss' AND i.employee = ?1 AND x.id <> ?2",
                    (&employee, o.id),
                    |r| r.get::<_, i64>(0),
                )? > 0
        } else {
            timesheet::read_leaves(c, &employee)?.iter().any(|l| {
                (o.id == 0 || l.order != o.id)
                    && (l.till.is_empty() || item.since <= l.till)
                    && (item.till.is_empty() || l.since <= item.till)
            })
        };
        if twice || taken {
            return Err(Error(format!(
                "{name}: на ці дні вже є наказ або відсутність."
            )));
        }
    }
    Ok(())
}

fn check_transfer(c: &Connection, o: &Order) -> Result<()> {
    for (n, item) in o.items.iter().enumerate() {
        let Value::Blob(employee) = value(&item.employee)? else {
            return Err(Error("Виберіть працівника.".into()));
        };
        check_date(&item.since)?;
        if item.position.trim().is_empty()
            && item.department.is_empty()
            && item.salary.trim().is_empty()
        {
            return Err(Error(
                "Вкажіть, що змінюється: посаду, підрозділ чи оклад.".into(),
            ));
        }
        if !item.salary.trim().is_empty() && hire::salary_of(item)? <= 0 {
            return Err(Error("Вкажіть оклад.".into()));
        }
        let name = title(c, &Value::Blob(employee.clone()))?;
        let day: usize = item.since[8..10].parse().unwrap_or(0);
        let works = timesheet::timesheet(c, &item.since[..7])?
            .rows
            .iter()
            .any(|r| r.employee == item.employee && r.days.get(day - 1).is_some_and(|d| !d.out));
        if !works {
            return Err(Error(format!("{name}: на цю дату не працює.")));
        }
        let twice = o.items[..n]
            .iter()
            .any(|x| x.employee == item.employee && x.since == item.since)
            || c.query_row(
                "SELECT count(*) FROM hr_item i JOIN hr_order x ON x.id = i.order_id
                 WHERE x.kind = 'transfer' AND i.employee = ?1 AND i.since = ?2 AND x.id <> ?3",
                (&employee, &item.since, o.id),
                |r| r.get::<_, i64>(0),
            )? > 0;
        if twice {
            return Err(Error(format!(
                "{name}: на цю дату вже є наказ про переведення."
            )));
        }
    }
    Ok(())
}

/// Записує новий наказ (`id` = 0) або виправляє наявний; повертає його ідентифікатор.
pub fn order_save(c: &Connection, o: &Order) -> Result<i64> {
    let mut o = o.clone();
    if o.number.trim().is_empty() {
        o.number = order_number(c, &o.date)?;
    }
    if o.kind == DISMISS || o.kind == HIRE || o.kind == TRANSFER {
        o.items.iter_mut().for_each(|i| i.till.clear());
    }
    let old = if o.id == 0 {
        None
    } else {
        Some(order(c, o.id)?)
    };
    let tx = c.unchecked_transaction()?;
    if let Some(old) = old.as_ref().filter(|old| old.kind == HIRE) {
        if o.kind != HIRE {
            return Err(Error("Вид записаного наказу не міняється.".into()));
        }
        // записи прийнятих створюються наново з тими самими ідентифікаторами
        for item in &old.items {
            match o.items.iter_mut().find(|i| i.employee == item.employee) {
                Some(kept) => {
                    // створену наказом особу можна виправити, а наявну з довідника — ні
                    kept.new_person = item.new_person;
                    kept.person.clone_from(&item.person);
                    kept.linked = item.linked;
                }
                None if hire::used(c, item)? => {
                    return Err(Error(format!(
                        "{}: про цього працівника вже є дані, прийняття не можна вилучити.",
                        item.name
                    )));
                }
                None => {}
            }
        }
        for item in &old.items {
            hire::revoke(c, item)?;
        }
    }
    check(c, &o)?;
    if o.kind == TRANSFER {
        // нової посади може ще не бути в довіднику
        for item in &mut o.items {
            item.position = item.position.trim().to_string();
            if !item.position.is_empty() {
                hire::named(c, "Должности", &item.position)?;
            }
        }
    }
    if o.kind == HIRE {
        for item in o.items.iter_mut().filter(|i| !i.linked) {
            hire::apply(c, item)?;
        }
    }
    check_closed(c, old.as_ref(), Some(&o))?;
    let id = store(&tx, o.id, &o)?;
    tx.commit()?;
    Ok(id)
}

/// Записує шапку та рядки наказу; `id` = 0 — новий.
pub(crate) fn store(tx: &Connection, id: i64, o: &Order) -> Result<i64> {
    let head = (
        &o.kind,
        o.number.trim(),
        &o.date,
        o.ground.trim(),
        o.basis.trim(),
    );
    let known: i64 = tx.query_row("SELECT count(*) FROM hr_order WHERE id = ?1", [id], |r| {
        r.get(0)
    })?;
    let id = if id == 0 {
        tx.execute(
            "INSERT INTO hr_order (kind, number, date, ground, basis) VALUES (?1, ?2, ?3, ?4, ?5)",
            head,
        )?;
        tx.last_insert_rowid()
    } else {
        // перенесений з іншої бази наказ зберігає свій номер запису
        if known == 0 {
            tx.execute(
                "INSERT INTO hr_order (id, kind, number, date, ground, basis)
                 VALUES (?1, '', '', '', '', '')",
                [id],
            )?;
        }
        tx.execute(
            "UPDATE hr_order SET kind = ?1, number = ?2, date = ?3, ground = ?4, basis = ?5
             WHERE id = ?6",
            (head.0, head.1, head.2, head.3, head.4, id),
        )?;
        tx.execute("DELETE FROM hr_item WHERE order_id = ?1", [id])?;
        id
    };
    for (line, item) in o.items.iter().enumerate() {
        let employee = value(&item.employee)?;
        tx.execute(
            "INSERT INTO hr_item (order_id, line, employee, since, till, person, new_person,
                 full_name, tax_code, birth, position, department, salary, linked)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
            oblik_storage::rusqlite::params![
                id,
                line as i64,
                &employee,
                &item.since,
                &item.till,
                value(&item.person)?,
                item.new_person,
                if o.kind == HIRE {
                    item.name.as_str()
                } else {
                    ""
                },
                item.tax_code.trim(),
                &item.birth,
                &item.position,
                value(&item.department)?,
                item.salary.trim(),
                item.linked,
            ],
        )?;
        if o.kind == HIRE || o.kind == TRANSFER {
            continue;
        }
        // відмітки з графіка в ці дні наказ скасовує; введені людиною лишаються
        let (from, to) = if o.kind == DISMISS {
            // після останнього дня роботи
            (format!("{}~", item.since), String::new())
        } else {
            (item.since.clone(), item.till.clone())
        };
        tx.execute(
            "DELETE FROM timesheet WHERE employee = ?1 AND planned = 1 AND date >= ?2
                 AND (?3 = '' OR date <= ?3)",
            (&employee, from, to),
        )?;
    }
    Ok(id)
}

pub fn order_delete(c: &Connection, id: i64) -> Result<()> {
    let old = order(c, id)?;
    check_closed(c, Some(&old), None)?;
    let tx = c.unchecked_transaction()?;
    if old.kind == HIRE {
        for item in &old.items {
            if hire::used(c, item)? {
                return Err(Error(format!(
                    "{}: про цього працівника вже є дані, прийняття не можна вилучити.",
                    item.name
                )));
            }
        }
        for item in old.items.iter().filter(|i| !i.linked) {
            hire::revoke(c, item)?;
            c.execute(
                "DELETE FROM timesheet WHERE employee = ?1",
                [value(&item.employee)?],
            )?;
        }
    }
    tx.execute("DELETE FROM hr_item WHERE order_id = ?1", [id])?;
    tx.execute("DELETE FROM hr_order WHERE id = ?1", [id])?;
    tx.execute(
        "DELETE FROM print_edit WHERE doc = ?1",
        [format!("hr:{id}").into_bytes()],
    )?;
    tx.commit()?;
    Ok(())
}

/// Проєкт наказу, що продовжує на наступний місяць відпустки без збереження,
/// які закінчуються в кінці місяця `month`. Не записується.
pub fn order_renew(c: &Connection, month: &str) -> Result<Order> {
    let m = salary::parse_month(month)?;
    let (year, next) = if m.month == 12 {
        (m.year + 1, 1)
    } else {
        (m.year, m.month + 1)
    };
    let since = calendar::date(year, next, 1);
    let till = calendar::date(year, next, calendar::days_in_month(year, next));
    let ending: Vec<Vec<u8>> = c
        .prepare(
            "SELECT i.employee FROM hr_item i JOIN hr_order o ON o.id = i.order_id
             WHERE o.kind = 'unpaid' AND i.till = ?1",
        )?
        .query_map([&m.last], |r| r.get(0))?
        .collect::<std::result::Result<_, _>>()?;
    let dismissals = dismissed(c)?;
    let mut items = Vec::new();
    for employee in ending {
        let covered = timesheet::read_leaves(c, &employee)?
            .iter()
            .any(|l| l.since <= till && (l.till.is_empty() || l.till >= since));
        if covered || dismissals.get(&employee).is_some_and(|d| *d < since) {
            continue;
        }
        let employee = Value::Blob(employee);
        items.push(OrderItem {
            name: title(c, &employee)?,
            employee: to_key(&employee),
            since: since.clone(),
            till: till.clone(),
            ..OrderItem::default()
        });
    }
    if items.is_empty() {
        return Err(Error(
            "Немає відпусток без збереження, які треба продовжити.".into(),
        ));
    }
    items.sort_by_cached_key(|i| i.name.to_lowercase());
    Ok(Order {
        kind: UNPAID.into(),
        number: order_number(c, &m.last)?,
        date: m.last,
        items,
        ..Order::default()
    })
}

/// Організація, від якої видаються накази.
pub(crate) fn organization(c: &Connection) -> Result<Option<Vec<u8>>> {
    if crate::meta::table(c, salary::DOC, Some("Документ"))?.is_none() {
        return Ok(None);
    }
    let document = Src::open(c, salary::DOC, Some("Документ"))?;
    Ok(match input::usual(c, &document.t, "Организация")? {
        Value::Blob(id) => Some(id),
        _ => None,
    })
}
