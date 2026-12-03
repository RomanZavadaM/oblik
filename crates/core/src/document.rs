//! Картка документа: реквізити, табличні частини, проводки та рухи регістрів.
use crate::card::{entry_row, CardRow, ENTRY_COLUMNS};
use crate::{browse, presentation, unhex};
use oblik_storage::rusqlite::{types::Value, Connection};
use oblik_storage::{Error, Result};
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct Section {
    pub title: String,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

#[derive(Debug, Serialize)]
pub struct Document {
    pub title: String,
    /// Вид, якщо такі документи можна вводити (і копіювати).
    pub form: Option<String>,
    /// Введений у цій програмі: можна змінити й вилучити.
    pub own: bool,
    pub fields: Vec<(String, String)>,
    pub parts: Vec<Section>,
    pub entries: Vec<CardRow>,
    pub movements: Vec<Section>,
}

struct Source {
    id: i64,
    sql_name: String,
    title: String,
    kind: String,
}

/// Індекс створюється за першої потреби; даних не змінює.
fn index(c: &Connection, table: i64, column: i64) -> Result<()> {
    c.execute_batch(&format!(
        "CREATE INDEX IF NOT EXISTS i{table}_{column} ON t{table} (c{column})"
    ))?;
    Ok(())
}

fn column(c: &Connection, table: i64, field: &str) -> Result<Option<i64>> {
    let mut q =
        c.prepare_cached("SELECT pos FROM src_column WHERE table_id = ?1 AND field = ?2")?;
    let mut found = q.query((table, field))?;
    Ok(match found.next()? {
        Some(r) => Some(r.get(0)?),
        None => None,
    })
}

/// Рядки таблиці, де колонка `field` посилається на документ.
fn related(c: &Connection, source: &Source, field: &str, id: &Value) -> Result<Option<Section>> {
    let Some(pos) = column(c, source.id, field)? else {
        return Ok(None);
    };
    index(c, source.id, pos)?;
    let (columns, rows) = browse::matching(c, source.id, pos, id, field)?;
    Ok((!rows.is_empty()).then(|| Section {
        title: source.title.clone(),
        columns,
        rows,
    }))
}

pub fn document(c: &Connection, id: &str) -> Result<Document> {
    let bytes = unhex(id)?;
    let value = Value::Blob(bytes.clone());
    let sources: Vec<Source> = c
        .prepare("SELECT id, sql_name, title, kind FROM src_table ORDER BY title")?
        .query_map([], |r| {
            Ok(Source {
                id: r.get(0)?,
                sql_name: r.get(1)?,
                title: r.get(2)?,
                kind: r.get(3)?,
            })
        })?
        .collect::<std::result::Result<_, _>>()?;
    let mut header = None;
    for source in sources.iter().filter(|s| s.kind == "Документ") {
        let Some(pos) = column(c, source.id, "ID")? else {
            continue;
        };
        index(c, source.id, pos)?;
        let (columns, mut rows) = browse::matching(c, source.id, pos, &value, "")?;
        if let Some(row) = rows.pop() {
            header = Some((source, columns.into_iter().zip(row).collect::<Vec<_>>()));
            break;
        }
    }
    let (source, fields) =
        header.ok_or_else(|| Error("Це не документ або його немає в базі.".into()))?;

    let prefix = format!("{}.", source.sql_name);
    let mut parts = Vec::new();
    for part in sources.iter().filter(|s| s.sql_name.starts_with(&prefix)) {
        if let Some(mut section) = related(c, part, "_Owner", &value)? {
            // власник і так відомий
            section.title = part.title.rsplit(": ").next().unwrap_or(&part.title).into();
            parts.push(section);
        }
    }
    let mut movements = Vec::new();
    for register in sources.iter().filter(|s| s.kind.starts_with("Регістр")) {
        if register.sql_name.starts_with("AccRg") {
            continue; // проводки показуються окремо
        }
        if let Some(section) = related(c, register, "Recorder", &value)? {
            movements.push(section);
        }
    }

    c.execute_batch("CREATE INDEX IF NOT EXISTS entry_doc ON entry (doc, line)")?;
    let mut q = c.prepare(&format!(
        "SELECT {ENTRY_COLUMNS} FROM entry WHERE doc = ?1 AND active = 1 ORDER BY line"
    ))?;
    let mut found = q.query([&value])?;
    let mut entries = Vec::new();
    while let Some(r) = found.next()? {
        entries.push(entry_row(c, r)?);
    }
    let name: String = c.query_row(
        "SELECT name FROM src_table WHERE id = ?1",
        [source.id],
        |r| r.get(0),
    )?;
    let form = crate::input::forms(c)?
        .iter()
        .any(|f| f.name == name)
        .then_some(name);
    let own = c.query_row(
        "SELECT count(*) FROM own_doc WHERE id = ?1",
        [&bytes],
        |r| r.get::<_, i64>(0),
    )? > 0;
    Ok(Document {
        title: presentation(c, &bytes)?,
        form,
        own,
        fields: fields.into_iter().filter(|(_, v)| !v.is_empty()).collect(),
        parts,
        entries,
        movements,
    })
}
