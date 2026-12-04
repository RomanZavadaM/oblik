//! Читання перенесених рядків за внутрішніми назвами реквізитів.
use crate::links;
use oblik_storage::rusqlite::{types::Value, Connection, OptionalExtension};
use oblik_storage::Result;
use std::collections::HashMap;

#[derive(Default)]
pub struct Record(HashMap<String, (Value, u32, String)>);

/// Реквізит як він лежить у таблиці: значення, знаків після коми, вид.
pub type Field<'a> = (&'a str, &'a Value, u32, &'a str);

impl Record {
    pub fn text(&self, name: &str) -> String {
        match self.0.get(name) {
            Some((Value::Text(t), ..)) => t.trim().to_string(),
            _ => String::new(),
        }
    }

    pub fn reference(&self, name: &str) -> Option<Vec<u8>> {
        match self.0.get(name) {
            Some((Value::Blob(b), ..)) if b.iter().any(|x| *x != 0) => Some(b.clone()),
            _ => None,
        }
    }

    /// Число з `scale` знаками після коми.
    pub fn number(&self, name: &str, scale: u32) -> i64 {
        match self.0.get(name) {
            Some((Value::Integer(n), own, _)) if *own <= scale => n * 10i64.pow(scale - own),
            Some((Value::Integer(n), own, _)) => n / 10i64.pow(own - scale),
            _ => 0,
        }
    }

    /// Гроші в копійках.
    pub fn money(&self, name: &str) -> i64 {
        self.number(name, 2)
    }

    pub fn flag(&self, name: &str) -> bool {
        matches!(self.0.get(name), Some((Value::Integer(n), ..)) if *n != 0)
    }

    /// Усі реквізити рядка.
    pub fn fields(&self) -> impl Iterator<Item = Field<'_>> {
        self.0
            .iter()
            .map(|(name, (value, scale, kind))| (name.as_str(), value, *scale, kind.as_str()))
    }

    /// Подання посилання; порожнє, якщо такого об'єкта не перенесено.
    pub fn shown(&self, c: &Connection, name: &str) -> Result<String> {
        match self.reference(name) {
            Some(id) => title(c, &id),
            None => Ok(self.text(name)),
        }
    }
}

pub fn title(c: &Connection, id: &[u8]) -> Result<String> {
    Ok(c.prepare_cached("SELECT text FROM ref WHERE id = ?1")?
        .query_row([id], |r| r.get(0))
        .optional()?
        .unwrap_or_default())
}

/// Рядки таблиці `table`, де реквізит `name` дорівнює `value`.
fn read(c: &Connection, table: i64, name: &str, value: &[u8]) -> Result<Vec<Record>> {
    let columns: Vec<(i64, String, u32, String)> = c
        .prepare_cached("SELECT pos, name, scale, kind FROM src_column WHERE table_id = ?1")?
        .query_map([table], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })?
        .collect::<std::result::Result<_, _>>()?;
    let Some((key, ..)) = columns.iter().find(|(_, n, ..)| n == name) else {
        return Ok(Vec::new());
    };
    let list: Vec<String> = columns.iter().map(|(p, ..)| format!("c{p}")).collect();
    let order = columns
        .iter()
        .find(|(_, n, ..)| n == "LineNo")
        .map(|(p, ..)| format!("c{p}"))
        .unwrap_or_else(|| "rowid".into());
    c.execute_batch(&format!(
        "CREATE INDEX IF NOT EXISTS i{table}_{key} ON t{table} (c{key})"
    ))?;
    let mut q = c.prepare(&format!(
        "SELECT {} FROM t{table} WHERE c{key} = ?1 ORDER BY {order}",
        list.join(",")
    ))?;
    let mut found = q.query([value])?;
    let mut out = Vec::new();
    while let Some(r) = found.next()? {
        let mut row = HashMap::new();
        for (i, (_, n, scale, kind)) in columns.iter().enumerate() {
            row.insert(n.clone(), (r.get(i)?, *scale, kind.clone()));
        }
        out.push(Record(row));
    }
    Ok(out)
}

fn table_named(c: &Connection, name: &str) -> Result<Option<i64>> {
    Ok(
        c.query_row("SELECT id FROM src_table WHERE name = ?1", [name], |r| {
            r.get(0)
        })
        .optional()?,
    )
}

/// Внутрішня назва таблиці, в якій лежить об'єкт.
pub fn kind_of(c: &Connection, id: &[u8]) -> Result<Option<(i64, String)>> {
    let Some(table) = links::table_of(c, id)? else {
        return Ok(None);
    };
    Ok(
        c.query_row("SELECT name FROM src_table WHERE id = ?1", [table], |r| {
            Ok((table, r.get(0)?))
        })
        .optional()?,
    )
}

/// Об'єкт за посиланням; порожній запис, якщо його немає.
pub fn object(c: &Connection, id: Option<Vec<u8>>) -> Result<Record> {
    let Some(id) = id else {
        return Ok(Record::default());
    };
    let Some((table, _)) = kind_of(c, &id)? else {
        return Ok(Record::default());
    };
    Ok(read(c, table, "ID", &id)?.pop().unwrap_or_default())
}

/// Таблична частина `name` (наприклад `Документ.Товары`) об'єкта.
pub fn part(c: &Connection, name: &str, owner: &[u8]) -> Result<Vec<Record>> {
    match table_named(c, name)? {
        Some(table) => read(c, table, "_Owner", owner),
        None => Ok(Vec::new()),
    }
}

/// Записи регістру відомостей `name` з реквізитом `by`, чинні на `date`, від новіших.
pub fn on_date(
    c: &Connection,
    name: &str,
    by: &str,
    value: &[u8],
    date: &str,
) -> Result<Vec<Record>> {
    let Some(table) = table_named(c, name)? else {
        return Ok(Vec::new());
    };
    let mut rows = read(c, table, by, value)?;
    // порівнюється лише день: кадрові зміни діють з дати
    let day = |t: &str| t.get(..10).unwrap_or(t).to_string();
    rows.retain(|r| day(&r.text("Period")) <= day(date));
    rows.sort_by_key(|r| std::cmp::Reverse(r.text("Period")));
    Ok(rows)
}
