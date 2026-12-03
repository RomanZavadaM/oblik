//! Зв'язки: кожне посилання веде в картку об'єкта, а картка знає, де об'єкт використано.
use crate::card::{entry_row, Card, ENTRY_COLUMNS};
use crate::{browse, hex, key, unhex, PAGE};
use oblik_storage::rusqlite::{types::Value, types::ValueRef, Connection, OptionalExtension};
use oblik_storage::{Error, Result};
use serde::Serialize;

/// Номер «таблиці» для рахунків плану: вони лежать окремо від перенесених таблиць.
pub(crate) const ACCOUNTS: i64 = 0;

/// Де об'єкт згадано: реквізит `column` таблиці `table`.
#[derive(Debug, Serialize)]
pub struct Usage {
    pub table: i64,
    pub pos: i64,
    pub kind: String,
    pub title: String,
    pub column: String,
    pub count: i64,
}

#[derive(Debug, Serialize)]
pub struct Usages {
    pub places: Vec<Usage>,
    /// Проводки з цим об'єктом в аналітиці (для рахунку — з самим рахунком).
    pub entries: i64,
}

/// Перелік усіх об'єктів («що це за посилання») складається один раз для бази.
pub(crate) fn ensure(c: &Connection) -> Result<()> {
    let built: Option<String> = c
        .query_row(
            "SELECT value FROM settings WHERE key = 'objects'",
            [],
            |r| r.get(0),
        )
        .optional()?;
    if built.is_some() {
        return Ok(());
    }
    let tables: Vec<(i64, i64)> = c
        .prepare(
            "SELECT t.id, k.pos FROM src_table t JOIN src_column k ON k.table_id = t.id
             WHERE k.field = 'ID' AND instr(t.sql_name, '.') = 0",
        )?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<std::result::Result<_, _>>()?;
    let tx = c.unchecked_transaction()?;
    tx.execute(
        "INSERT OR IGNORE INTO object SELECT id, ?1 FROM account",
        [ACCOUNTS],
    )?;
    for (table, pos) in tables {
        tx.execute(
            &format!(
                "INSERT OR IGNORE INTO object SELECT c{pos}, ?1 FROM t{table}
                 WHERE typeof(c{pos}) = 'blob'"
            ),
            [table],
        )?;
    }
    tx.execute("INSERT INTO settings VALUES ('objects', '1')", [])?;
    tx.commit()?;
    Ok(())
}

/// Таблиця, в якій лежить об'єкт.
pub(crate) fn table_of(c: &Connection, id: &[u8]) -> Result<Option<i64>> {
    Ok(
        c.prepare_cached("SELECT table_id FROM object WHERE id = ?1")?
            .query_row([id], |r| r.get(0))
            .optional()?,
    )
}

/// Куди веде значення; `None` — нікуди (число, текст, перелік).
pub(crate) fn link(c: &Connection, value: ValueRef) -> Result<Option<String>> {
    Ok(match value {
        ValueRef::Blob(id) if table_of(c, id)?.is_some() => Some(hex(id)),
        _ => None,
    })
}

struct Place {
    table: i64,
    sql_name: String,
    kind: String,
    title: String,
    columns: Vec<(i64, String, String)>,
}

pub fn usages(c: &Connection, id: &str) -> Result<Usages> {
    ensure(c)?;
    let bytes = unhex(id)?;
    let own = table_of(c, &bytes)?.ok_or_else(|| Error("Об'єкта немає в базі.".into()))?;
    let own: Option<(String, String)> = c
        .query_row(
            "SELECT sql_name, kind FROM src_table WHERE id = ?1",
            [own],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let mut places: Vec<Place> = Vec::new();
    let mut q = c.prepare(
        "SELECT t.id, t.sql_name, t.kind, t.title, k.pos, k.field, k.title
         FROM src_table t JOIN src_column k ON k.table_id = t.id
         WHERE k.kind IN ('ref', 'any') AND k.field <> 'ID'
             AND t.kind NOT IN ('Регістр бухгалтерії', 'Субконто проводок', 'Журнал документів')
         ORDER BY t.kind, t.title, t.id, k.pos",
    )?;
    let mut found = q.query([])?;
    while let Some(r) = found.next()? {
        let table: i64 = r.get(0)?;
        let sql_name: String = r.get(1)?;
        let field: String = r.get(5)?;
        // власні табличні частини та рухи вже показані в самій картці
        if let Some((name, kind)) = &own {
            let part = field == "_Owner" && sql_name.starts_with(&format!("{name}."));
            if part || (field == "Recorder" && kind == "Документ") {
                continue;
            }
        }
        if places.last().is_none_or(|p| p.table != table) {
            places.push(Place {
                table,
                sql_name,
                kind: r.get(2)?,
                title: r.get(3)?,
                columns: Vec::new(),
            });
        }
        if let Some(place) = places.last_mut() {
            place.columns.push((r.get(4)?, field, r.get(6)?));
        }
    }
    let value = Value::Blob(bytes.clone());
    let mut out = Vec::new();
    for place in places {
        // один прохід по таблиці на всі її реквізити-посилання
        let sums: Vec<String> = place
            .columns
            .iter()
            .map(|(pos, ..)| format!("sum(c{pos} IS ?1)"))
            .collect();
        let counts: Vec<i64> = c.query_row(
            &format!(
                "SELECT {} FROM t{} /* {} */",
                sums.join(","),
                place.table,
                place.sql_name.replace('*', "")
            ),
            [&value],
            |r| {
                (0..place.columns.len())
                    .map(|i| Ok(r.get::<_, Option<i64>>(i)?.unwrap_or(0)))
                    .collect()
            },
        )?;
        for ((pos, _, column), count) in place.columns.iter().zip(counts) {
            if count > 0 {
                out.push(Usage {
                    table: place.table,
                    pos: *pos,
                    kind: place.kind.clone(),
                    title: place.title.clone(),
                    column: column.clone(),
                    count,
                });
            }
        }
    }
    let entries = c.query_row(
        &format!(
            "SELECT count(*) FROM entry WHERE active = 1 AND ({})",
            with_object(c, &bytes)?
        ),
        [&value],
        |r| r.get(0),
    )?;
    Ok(Usages {
        places: out,
        entries,
    })
}

/// Умова на проводки з об'єктом `?1`.
fn with_object(c: &Connection, id: &[u8]) -> Result<&'static str> {
    c.execute_batch(
        "CREATE INDEX IF NOT EXISTS entry_doc ON entry (doc, line);
         CREATE INDEX IF NOT EXISTS entry_dim_value ON entry_dim (value);",
    )?;
    Ok(if table_of(c, id)? == Some(ACCOUNTS) {
        "dt = ?1 OR ct = ?1"
    } else {
        "id IN (SELECT e.id FROM entry_dim d JOIN entry e ON e.doc IS d.doc AND e.line = d.line
                WHERE d.value = ?1)"
    })
}

/// Рядки одного місця використання: для документів — колонки журналу, для решти —
/// усі, крім порожніх на цій сторінці та тієї, за якою відібрано.
pub fn usage_rows(
    c: &Connection,
    id: &str,
    table: i64,
    pos: i64,
    page: usize,
) -> Result<browse::Page> {
    let kind: String = c.query_row("SELECT kind FROM src_table WHERE id = ?1", [table], |r| {
        r.get(0)
    })?;
    let filter = browse::Filter {
        group: Some((pos, key(ValueRef::Blob(&unhex(id)?)))),
        journal: kind == "Документ",
        ..browse::Filter::default()
    };
    let mut found = browse::table_rows(c, table, &filter, page)?;
    if !filter.journal {
        let keep: Vec<bool> = (0..found.columns.len())
            .map(|i| found.positions[i] != pos && found.rows.iter().any(|r| !r[i].is_empty()))
            .collect();
        retain(&mut found.columns, &keep);
        retain(&mut found.positions, &keep);
        found.rows.iter_mut().for_each(|r| retain(r, &keep));
        found.links.iter_mut().for_each(|r| retain(r, &keep));
    }
    Ok(found)
}

fn retain<T>(list: &mut Vec<T>, keep: &[bool]) {
    let mut keep = keep.iter();
    list.retain(|_| keep.next() == Some(&true));
}

/// Проводки з об'єктом, спочатку найновіші.
pub fn usage_entries(c: &Connection, id: &str, page: usize) -> Result<Card> {
    ensure(c)?;
    let bytes = unhex(id)?;
    let condition = format!("active = 1 AND ({})", with_object(c, &bytes)?);
    let value = Value::Blob(bytes);
    let total: i64 = c.query_row(
        &format!("SELECT count(*) FROM entry WHERE {condition}"),
        [&value],
        |r| r.get(0),
    )?;
    let mut q = c.prepare(&format!(
        "SELECT {ENTRY_COLUMNS} FROM entry WHERE {condition}
         ORDER BY period DESC, doc, line LIMIT {PAGE} OFFSET {}",
        page * PAGE
    ))?;
    let mut found = q.query([&value])?;
    let mut rows = Vec::new();
    while let Some(r) = found.next()? {
        rows.push(entry_row(c, r)?);
    }
    Ok(Card {
        rows,
        total: total as usize,
    })
}
