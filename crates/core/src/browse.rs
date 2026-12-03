//! Перегляд будь-якого перенесеного довідника, документа чи регістру.
use crate::{date_ua, presentation, scaled, shown, PAGE};
use oblik_storage::rusqlite::{functions::FunctionFlags, types::ValueRef, Connection};
use oblik_storage::{Error, Result};
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct TableInfo {
    pub id: i64,
    pub kind: String,
    pub title: String,
    pub rows: i64,
}

#[derive(Debug, Serialize)]
pub struct Page {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub total: usize,
}

pub fn tables(c: &Connection) -> Result<Vec<TableInfo>> {
    let mut q = c.prepare("SELECT id, kind, title, rows FROM src_table")?;
    let mut out: Vec<TableInfo> = q
        .query_map([], |r| {
            Ok(TableInfo {
                id: r.get(0)?,
                kind: r.get(1)?,
                title: r.get(2)?,
                rows: r.get(3)?,
            })
        })?
        .collect::<std::result::Result<_, _>>()?;
    out.sort_by_cached_key(|t| (t.kind.to_lowercase(), t.title.to_lowercase()));
    Ok(out)
}

struct Column {
    sql: String,
    title: String,
    kind: String,
    scale: u32,
    field: String,
}

/// Пошук без урахування регістру, зокрема для кирилиці.
fn add_search(c: &Connection) -> Result<()> {
    c.create_scalar_function(
        "has",
        2,
        FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC,
        |ctx| {
            let needle: String = ctx.get(1)?;
            Ok(match ctx.get_raw(0) {
                ValueRef::Text(t) => String::from_utf8_lossy(t).to_lowercase().contains(&needle),
                _ => false,
            })
        },
    )?;
    Ok(())
}

pub fn table_rows(c: &Connection, table: i64, search: &str, page: usize) -> Result<Page> {
    let exists: i64 = c.query_row(
        "SELECT count(*) FROM src_table WHERE id = ?1",
        [table],
        |r| r.get(0),
    )?;
    if exists == 0 {
        return Err(Error("Такої таблиці немає.".into()));
    }
    // службові колонки не показуються
    let mut q = c.prepare(
        "SELECT pos, title, kind, scale, field FROM src_column
         WHERE table_id = ?1 AND field NOT IN ('ID', 'NumberPrefix', 'PredefinedID', 'Fld9785')
         ORDER BY pos",
    )?;
    let columns: Vec<Column> = q
        .query_map([table], |r| {
            Ok(Column {
                sql: format!("c{}", r.get::<_, i64>(0)?),
                title: r.get(1)?,
                kind: r.get(2)?,
                scale: r.get(3)?,
                field: r.get(4)?,
            })
        })?
        .collect::<std::result::Result<_, _>>()?;
    if columns.is_empty() {
        return Ok(Page {
            columns: Vec::new(),
            rows: Vec::new(),
            total: 0,
        });
    }

    let needle = search.trim().to_lowercase();
    let mut condition = String::from("?1 = ''");
    if !needle.is_empty() {
        add_search(c)?;
        for col in &columns {
            let n = &col.sql;
            match col.kind.as_str() {
                "str" | "date" => condition.push_str(&format!(" OR has({n}, ?1)")),
                "ref" => condition.push_str(&format!(
                    " OR {n} IN (SELECT id FROM ref WHERE has(text, ?1))"
                )),
                "any" => condition.push_str(&format!(
                    " OR has({n}, ?1) OR {n} IN (SELECT id FROM ref WHERE has(text, ?1))"
                )),
                _ => {}
            }
        }
    }
    let total: i64 = c.query_row(
        &format!("SELECT count(*) FROM t{table} WHERE {condition}"),
        [&needle],
        |r| r.get(0),
    )?;
    let list: Vec<&str> = columns.iter().map(|c| c.sql.as_str()).collect();
    // документи й записи регістрів — спочатку найновіші
    let order = columns
        .iter()
        .find(|c| c.field == "Date_Time" || c.field == "Period")
        .map_or("rowid".to_string(), |c| format!("{} DESC, rowid", c.sql));
    let mut q = c.prepare(&format!(
        "SELECT {} FROM t{table} WHERE {condition} ORDER BY {order} LIMIT {PAGE} OFFSET ?2",
        list.join(",")
    ))?;
    let mut found = q.query((&needle, (page * PAGE) as i64))?;
    let mut rows = Vec::new();
    while let Some(r) = found.next()? {
        let mut row = Vec::with_capacity(columns.len());
        for (i, col) in columns.iter().enumerate() {
            let value = r.get_ref(i)?;
            row.push(match (col.kind.as_str(), value) {
                (_, ValueRef::Null) => String::new(),
                ("num", ValueRef::Integer(n)) => scaled(n, col.scale),
                ("bool", ValueRef::Integer(n)) | ("any", ValueRef::Integer(n)) => {
                    if n != 0 { "так" } else { "ні" }.to_string()
                }
                ("ref", ValueRef::Blob(id)) => presentation(c, id)?,
                ("date", value) => date_ua(&shown(c, value)?),
                (_, value) => shown(c, value)?,
            });
        }
        rows.push(row);
    }
    Ok(Page {
        columns: columns.into_iter().map(|c| c.title).collect(),
        rows,
        total: total as usize,
    })
}
