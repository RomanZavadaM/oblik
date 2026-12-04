//! Прийняття на роботу: наказ створює ті самі записи довідників і кадрових даних,
//! що й перенесені з 1С, тож табель, зарплата та звіти бачать нового працівника.

use crate::input::parse_scaled;
use crate::orders::OrderItem;
use crate::salary::{self, empty, title, value, Src};
use crate::{check_date, meta};
use oblik_storage::rusqlite::{types::Value, Connection, OptionalExtension};
use oblik_storage::{Error, Result};

pub(crate) const STAFF: &str = "ТекущиеКадровыеДанныеСотрудников";
const RATES: &str = "ТекущаяТарифнаяСтавкаСотрудников";
const NO_DATE: &str = "0001-01-01 00:00:00";

fn table(c: &Connection, name: &str) -> Result<meta::Table> {
    meta::table(c, name, None)?.ok_or_else(|| {
        Error(format!(
            "У базі немає таблиці «{name}»: прийняти працівника нікуди."
        ))
    })
}

fn new_id(c: &Connection) -> Result<Vec<u8>> {
    Ok(c.query_row("SELECT randomblob(16)", [], |r| r.get(0))?)
}

fn blob(key: &str) -> Result<Option<Vec<u8>>> {
    Ok(match value(key)? {
        Value::Blob(b) if !b.is_empty() => Some(b),
        _ => None,
    })
}

fn text(t: &str) -> Value {
    Value::Text(t.into())
}

/// Назва для посилання та картка, у яку воно веде.
fn register(c: &Connection, id: &[u8], table: &meta::Table, name: &str) -> Result<()> {
    c.execute(
        "INSERT OR REPLACE INTO ref (id, text) VALUES (?1, ?2)",
        (id, name),
    )?;
    c.execute(
        "INSERT OR REPLACE INTO object (id, table_id) VALUES (?1, ?2)",
        (id, table.id),
    )?;
    Ok(())
}

/// Перевіряє введене про нового працівника.
pub(crate) fn check(c: &Connection, item: &OrderItem) -> Result<()> {
    let person = blob(&item.person)?;
    let name = item.name.trim();
    if person.is_none() && name.split_whitespace().count() < 2 {
        return Err(Error("Вкажіть прізвище та ім’я працівника.".into()));
    }
    check_date(&item.since)?;
    if item.position.trim().is_empty() {
        return Err(Error("Вкажіть посаду.".into()));
    }
    if salary_of(item)? <= 0 {
        return Err(Error("Вкажіть оклад.".into()));
    }
    if !item.birth.is_empty() {
        check_date(&item.birth)?;
    }
    let code = item.tax_code.trim();
    if !code.is_empty() {
        if code.len() != 10 || !code.bytes().all(|b| b.is_ascii_digit()) {
            return Err(Error(
                "Податковий номер (РНОКПП) складається з 10 цифр.".into(),
            ));
        }
        if person.is_none() {
            let people = table(c, "ФизическиеЛица")?;
            if !people.rows(c, "КодПоДРФО", &text(code))?.is_empty() {
                return Err(Error(
                    "Особа з таким податковим номером уже є: виберіть її з довідника.".into(),
                ));
            }
        }
    }
    Ok(())
}

pub(crate) fn salary_of(item: &OrderItem) -> Result<i64> {
    parse_scaled(item.salary.trim(), 2)
}

/// Наступний код співробітника: останній, збільшений на одиницю.
fn next_code(c: &Connection, staff: &meta::Table) -> Result<String> {
    if staff.column("Code").is_none() {
        return Ok(String::new());
    }
    let last: Option<String> = c
        .query_row(
            &format!(
                "SELECT {0} FROM t{1} ORDER BY {0} DESC LIMIT 1",
                staff.sql("Code"),
                staff.id
            ),
            [],
            |r| r.get(0),
        )
        .optional()?
        .flatten();
    let last = last.unwrap_or_default();
    let head = last.trim_end_matches(|c: char| c.is_ascii_digit());
    let digits = &last[head.len()..];
    let next = digits.parse::<u64>().unwrap_or(0) + 1;
    Ok(format!("{head}{next:0width$}", width = digits.len().max(1)))
}

/// Знаходить за назвою або додає в довідник.
pub(crate) fn named(c: &Connection, catalog: &str, name: &str) -> Result<Vec<u8>> {
    let t = table(c, catalog)?;
    if let Some(row) = t.rows(c, "Description", &text(name))?.into_iter().next() {
        if let Some(Value::Blob(id)) = row.get("ID") {
            return Ok(id.clone());
        }
    }
    let id = new_id(c)?;
    t.insert(
        c,
        vec![
            ("ID", Value::Blob(id.clone())),
            ("Marked", Value::Integer(0)),
            ("Description", text(name)),
        ],
    )?;
    register(c, &id, &t, name)?;
    Ok(id)
}

/// Записує працівника; порожні `employee` та `person` дістають нові ідентифікатори.
pub(crate) fn apply(c: &Connection, item: &mut OrderItem) -> Result<()> {
    let organization = crate::orders::organization(c)?;
    let organization = organization.map_or(Value::Null, Value::Blob);
    let people = table(c, "ФизическиеЛица")?;
    let person = match blob(&item.person)? {
        Some(id) if !item.new_person => {
            item.name = title(c, &Value::Blob(id.clone()))?;
            id
        }
        known => {
            let id = match known {
                Some(id) => id,
                None => new_id(c)?,
            };
            item.new_person = true;
            let name = item.name.split_whitespace().collect::<Vec<_>>().join(" ");
            item.name = name.clone();
            let birth = if item.birth.is_empty() {
                NO_DATE.to_string()
            } else {
                format!("{} 00:00:00", item.birth)
            };
            people.insert(
                c,
                vec![
                    ("ID", Value::Blob(id.clone())),
                    ("Marked", Value::Integer(0)),
                    // у перенесених довідниках 1 означає елемент, а не групу
                    ("Folder", Value::Integer(1)),
                    ("Description", text(&name)),
                    ("ФИО", text(&name)),
                    ("НаименованиеСлужебное", text(&name)),
                    ("ДатаРождения", text(&birth)),
                    ("КодПоДРФО", text(item.tax_code.trim())),
                ],
            )?;
            register(c, &id, &people, &name)?;
            if let Some(full) = meta::table(c, "ФИОФизическихЛиц", None)? {
                let mut parts = name.split_whitespace();
                let (last, first) = (
                    parts.next().unwrap_or_default().to_string(),
                    parts.next().unwrap_or_default().to_string(),
                );
                full.insert(
                    c,
                    vec![
                        ("Period", text(&format!("{} 00:00:00", item.since))),
                        ("ФизическоеЛицо", Value::Blob(id.clone())),
                        ("Фамилия", Value::Text(last)),
                        ("Имя", Value::Text(first)),
                        ("Отчество", Value::Text(parts.collect::<Vec<_>>().join(" "))),
                    ],
                )?;
            }
            id
        }
    };
    item.person = salary::to_key(&Value::Blob(person.clone()));
    let employee = match blob(&item.employee)? {
        Some(id) => id,
        None => new_id(c)?,
    };
    item.employee = salary::to_key(&Value::Blob(employee.clone()));
    item.position = item.position.trim().to_string();
    let position = named(c, "Должности", &item.position)?;
    let department = blob(&item.department)?.map_or(Value::Null, Value::Blob);

    let employees = table(c, "Сотрудники")?;
    let code = next_code(c, &employees)?;
    employees.insert(
        c,
        vec![
            ("ID", Value::Blob(employee.clone())),
            ("Marked", Value::Integer(0)),
            ("Code", Value::Text(code)),
            ("Description", text(&item.name)),
            ("ФизическоеЛицо", Value::Blob(person.clone())),
            ("Актуальность", Value::Integer(1)),
            ("ВАрхиве", Value::Integer(0)),
            ("ГоловнаяОрганизация", organization.clone()),
        ],
    )?;
    register(c, &employee, &employees, &item.name)?;

    let keys = vec![
        ("ФизическоеЛицо", Value::Blob(person)),
        ("Сотрудник", Value::Blob(employee)),
        ("ГоловнаяОрганизация", organization.clone()),
        ("ТекущаяОрганизация", organization),
    ];
    let mut job = keys.clone();
    job.extend([
        ("ТекущееПодразделение", department),
        ("ТекущаяДолжность", Value::Blob(position)),
        ("ДатаПриема", text(&format!("{} 00:00:00", item.since))),
        ("ДатаУвольнения", text(NO_DATE)),
        ("ОсновноеРабочееМестоВОрганизации", Value::Integer(1)),
    ]);
    table(c, STAFF)?.insert(c, job)?;
    table(c, RATES)?;
    let rates = Src::open(c, RATES, None)?;
    let scale = rates
        .scales
        .get("ТекущаяТарифнаяСтавка")
        .copied()
        .unwrap_or(2);
    let mut rate = keys;
    // категорія ЄСВ — та, що в більшості працівників; особливу задають окремо
    if rates.t.column("ТекущаяКатегорияЕСВ").is_some() {
        let usual: Option<Vec<u8>> = c
            .query_row(
                &format!(
                    "SELECT {0} FROM t{1} WHERE {0} IS NOT NULL GROUP BY {0}
                     ORDER BY count(*) DESC LIMIT 1",
                    rates.t.sql("ТекущаяКатегорияЕСВ"),
                    rates.t.id
                ),
                [],
                |r| r.get(0),
            )
            .optional()?;
        rate.push((
            "ТекущаяКатегорияЕСВ",
            usual.map_or(Value::Null, Value::Blob),
        ));
    }
    rate.push((
        "ТекущаяТарифнаяСтавка",
        Value::Integer(parse_scaled(item.salary.trim(), scale)?),
    ));
    rates.t.insert(c, rate)?;
    Ok(())
}

/// Прибирає записи, створені `apply`; особу — лише створену тут і більше ніде не потрібну.
pub(crate) fn revoke(c: &Connection, item: &OrderItem) -> Result<()> {
    if item.linked {
        return Ok(());
    }
    let Some(employee) = blob(&item.employee)? else {
        return Ok(());
    };
    let id = Value::Blob(employee.clone());
    table(c, "Сотрудники")?.delete(c, "ID", &id)?;
    table(c, STAFF)?.delete(c, "Сотрудник", &id)?;
    table(c, RATES)?.delete(c, "Сотрудник", &id)?;
    let mut gone = vec![employee];
    if let Some(person) = blob(&item.person)?.filter(|_| item.new_person) {
        let value = Value::Blob(person.clone());
        if table(c, "Сотрудники")?
            .rows(c, "ФизическоеЛицо", &value)?
            .is_empty()
        {
            table(c, "ФизическиеЛица")?.delete(c, "ID", &value)?;
            if let Some(full) = meta::table(c, "ФИОФизическихЛиц", None)? {
                full.delete(c, "ФизическоеЛицо", &value)?;
            }
            gone.push(person);
        }
    }
    for id in gone {
        c.execute("DELETE FROM ref WHERE id = ?1", [&id])?;
        c.execute("DELETE FROM object WHERE id = ?1", [&id])?;
    }
    Ok(())
}

/// Чи є вже дані про прийнятого працівника, крім самого прийняття.
pub(crate) fn used(c: &Connection, item: &OrderItem) -> Result<bool> {
    let Some(employee) = blob(&item.employee)?.filter(|_| !item.linked) else {
        return Ok(false);
    };
    for sql in [
        "SELECT count(*) FROM timesheet WHERE employee = ?1 AND planned = 0",
        "SELECT count(*) FROM absence WHERE employee = ?1",
        "SELECT count(*) FROM hr_item i JOIN hr_order o ON o.id = i.order_id
         WHERE o.kind <> 'hire' AND i.employee = ?1",
    ] {
        if c.query_row(sql, [&employee], |r| r.get::<_, i64>(0))? > 0 {
            return Ok(true);
        }
    }
    let id = Value::Blob(employee);
    if empty(&id) {
        return Ok(false);
    }
    for name in [
        format!("{}.Начисления", salary::DOC),
        "НачисленияУдержанияПоСотрудникам".to_string(),
    ] {
        if let Some(t) = meta::table(c, &name, None)? {
            if !t.rows(c, "Сотрудник", &id)?.is_empty() {
                return Ok(true);
            }
        }
    }
    Ok(false)
}
