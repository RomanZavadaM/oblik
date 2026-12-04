//! Усі реквізити об'єкта під їхніми внутрішніми назвами, щоб новий бланк не потребував коду:
//! `{{doc.Реквізит}}`, `{{#part.Частина}}{{n}} {{Реквізит}}{{/part.Частина}}`, `{{sum.Частина.Реквізит}}`.
//! Для посилань ще `.code`, `.full`, `.tax_code`, `.inn`, `.unit`, `.amount`.
use super::record::{self, object, Record};
use super::template::Data;
use super::words;
use crate::scaled;
use oblik_storage::rusqlite::{types::Value, Connection};
use oblik_storage::Result;
use std::collections::BTreeMap;

const HIDDEN: &[&str] = &["ID", "_Owner", "_Version", "ОбластьДанныхОсновныеДанные"];

/// Дата без часу; порожня «нульова» дата 1С не показується.
pub fn day(text: &str) -> String {
    match text.get(..10) {
        Some(d) if !d.starts_with("0001") => crate::date_ua(d),
        _ => String::new(),
    }
}

fn number(value: i64, scale: u32, kind: &str) -> String {
    match (kind, scale) {
        _ if value == 0 => String::new(),
        (_, 0) => value.to_string(),
        (_, 2) => scaled(value, 2),
        (_, scale) => scaled(value, scale)
            .trim_end_matches('0')
            .trim_end_matches(',')
            .to_string(),
    }
}

/// Додаткові відомості про те, на що вказує посилання.
fn related(c: &Connection, d: &mut Data, key: &str, id: &[u8]) -> Result<()> {
    let found = object(c, Some(id.to_vec()))?;
    // співробітник веде до фізичної особи: податковий номер і повне ім'я там
    let person = match found.reference("ФизическоеЛицо") {
        Some(person) => object(c, Some(person))?,
        None => Record::default(),
    };
    let first = |names: &[&str]| {
        names
            .iter()
            .flat_map(|n| [found.text(n), person.text(n)])
            .find(|v| !v.is_empty())
            .unwrap_or_default()
    };
    let mut full = first(&["ФИО", "НаименованиеПолное"]);
    if full.is_empty() {
        full = record::title(c, id)?;
    }
    let amount = found.money("СуммаДокумента");
    d.set(&format!("{key}.code"), first(&["Code"]))
        .set(&format!("{key}.full"), full)
        .set(
            &format!("{key}.tax_code"),
            first(&["КодПоДРФО", "КодПоЕДРПОУ"]),
        )
        .set(&format!("{key}.inn"), first(&["ИНН"]))
        .set(
            &format!("{key}.unit"),
            found.shown(c, "БазоваяЕдиницаИзмерения")?,
        )
        .set(&format!("{key}.amount"), number(amount, 2, "num"));
    Ok(())
}

fn put(c: &Connection, d: &mut Data, prefix: &str, record: &Record) -> Result<()> {
    for (name, value, scale, kind) in record.fields() {
        if HIDDEN.contains(&name) {
            continue;
        }
        let key = format!("{prefix}{name}");
        let mut reference = None;
        let text = match value {
            Value::Integer(n) if kind == "bool" => {
                if *n != 0 {
                    "так".into()
                } else {
                    String::new()
                }
            }
            Value::Integer(n) => number(*n, scale, kind),
            Value::Text(t) if kind == "date" => day(t),
            Value::Text(t) => t.trim().to_string(),
            Value::Blob(b) if b.iter().any(|x| *x != 0) => {
                reference = Some(b.as_slice());
                record::title(c, b)?
            }
            _ => String::new(),
        };
        // порожнє теж записується, щоб рядок не брав значення з заголовка
        d.set(&key, text);
        match reference {
            Some(id) => related(c, d, &key, id)?,
            None if kind == "ref" => {
                for extra in ["code", "full", "tax_code", "inn", "unit", "amount"] {
                    d.set(&format!("{key}.{extra}"), "");
                }
            }
            None => {}
        }
    }
    Ok(())
}

/// Реквізити та всі табличні частини з підсумками числових колонок.
pub fn add(c: &Connection, d: &mut Data, name: &str, id: &[u8], doc: &Record) -> Result<()> {
    put(c, d, "doc.", doc)?;
    let kopecks = doc.money("СуммаДокумента");
    d.set("doc.СуммаДокумента_words", words::hryvnias(kopecks));
    let parts: Vec<String> = c
        .prepare_cached("SELECT name FROM src_table WHERE name LIKE ?1 || '.%'")?
        .query_map([name], |r| r.get(0))?
        .collect::<std::result::Result<_, _>>()?;
    for full in parts {
        let short = &full[name.len() + 1..];
        let records = record::part(c, &full, id)?;
        let mut totals: BTreeMap<String, (i64, u32)> = BTreeMap::new();
        let mut rows = Vec::new();
        for (i, r) in records.iter().enumerate() {
            let mut row = Data::default();
            row.set("n", (i + 1).to_string());
            put(c, &mut row, "", r)?;
            for (field, value, scale, kind) in r.fields() {
                if let (Value::Integer(n), "num", 2..) = (value, kind, scale) {
                    let total = totals.entry(field.to_string()).or_insert((0, scale));
                    total.0 += n;
                }
            }
            rows.push(row);
        }
        d.set(&format!("count.{short}"), rows.len().to_string())
            .list(&format!("part.{short}"), rows);
        for (field, (total, scale)) in totals {
            d.set(&format!("sum.{short}.{field}"), number(total, scale, "num"));
        }
    }
    Ok(())
}
