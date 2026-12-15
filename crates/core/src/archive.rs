//! Архів сформованих звітів. Зберігаємо готові рядки, які бачив користувач,
//! тому подальші зміни проводок їх не переписують. Це не подання звітності.
use oblik_storage::rusqlite::Connection;
use oblik_storage::{Error, Result};
use serde::Serialize;

/// Найбільше рядків і байтів одного примірника, щоб архів не роздував базу.
const MAX_LINES: usize = 60_000;
const MAX_BYTES: usize = 32 * 1024 * 1024;
const MAX_TITLE: usize = 300;

#[derive(Debug, Serialize)]
pub struct ArchiveItem {
    pub id: i64,
    pub created: String,
    pub title: String,
    pub lines: i64,
    /// Звідки примірник: `account` або `register`.
    pub source: String,
}

struct Stored {
    created: String,
    title: String,
    params: String,
    body: String,
}

#[derive(Debug, Serialize)]
pub struct ArchiveCopy {
    pub id: i64,
    pub created: String,
    pub title: String,
    pub params: String,
    pub rows: Vec<Vec<String>>,
}

const LIST: &str =
    "SELECT id, created, title, lines, COALESCE(json_extract(params, '$.source'), '')
    FROM report_archive ORDER BY id DESC";

/// Новіші примірники першими.
pub fn report_archive(c: &Connection) -> Result<Vec<ArchiveItem>> {
    let found = c
        .prepare(LIST)?
        .query_map([], |r| {
            Ok(ArchiveItem {
                id: r.get(0)?,
                created: r.get(1)?,
                title: r.get(2)?,
                lines: r.get(3)?,
                source: r.get(4)?,
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(found)
}

/// Записує новий примірник. Наявні не змінюються: повторне збереження
/// створює ще один примірник із власною датою.
pub fn archive_save(
    c: &Connection,
    title: &str,
    params: &str,
    rows: &[Vec<String>],
) -> Result<i64> {
    if rows.is_empty() {
        return Err(Error("Звіт порожній, нічого записати в архів.".into()));
    }
    if !serde_json::from_str::<serde_json::Value>(params)?.is_object() {
        return Err(Error("Перевірте налаштування звіту.".into()));
    }
    let body = serde_json::to_string(rows)?;
    if rows.len() > MAX_LINES || body.len() > MAX_BYTES {
        return Err(Error("Звіт завеликий для архіву.".into()));
    }
    let title: String = title.trim().chars().take(MAX_TITLE).collect();
    c.execute(
        "INSERT INTO report_archive (created, title, params, body, lines)
         VALUES (strftime('%Y-%m-%d %H:%M:%S', 'now', 'localtime'), ?1, ?2, ?3, ?4)",
        (title, params, body, rows.len() as i64),
    )?;
    Ok(c.last_insert_rowid())
}

/// Зберігає відбір імпортованого регістру так само, як його бачить користувач.
/// Межі ті самі, що в Excel: до 10 000 рядків і 500 000 клітинок.
pub fn archive_register(
    c: &Connection,
    id: i64,
    filter: &crate::Filter,
    title: &str,
    params: &str,
) -> Result<i64> {
    crate::links::ensure(c)?;
    let tx = c.unchecked_transaction()?;
    let name: String = tx.query_row(
        "SELECT title FROM src_table WHERE id=?1
         AND kind IN ('Регістр відомостей','Регістр накопичення')",
        [id],
        |r| r.get(0),
    )?;
    let label = if title.trim().is_empty() {
        name
    } else {
        title.to_owned()
    };
    let mut data = crate::table_rows(&tx, id, filter, 0)?;
    let width = data.columns.len();
    if width == 0 || data.total > 10000 || data.total.saturating_mul(width) > 500000 {
        return Err(Error("Звузьте відбір регістру.".into()));
    }
    let mut heading = vec![String::new(); width];
    heading[0] = label.clone();
    let mut rows = vec![heading, data.columns.clone()];
    for page in 0..data.total.div_ceil(crate::PAGE) {
        if page > 0 {
            data = crate::table_rows(&tx, id, filter, page)?;
        }
        rows.extend_from_slice(&data.rows);
    }
    tx.commit()?;
    archive_save(c, &label, params, &rows)
}

/// Збережені рядки без перерахунку.
pub fn archive_rows(c: &Connection, id: i64) -> Result<ArchiveCopy> {
    let found = c
        .prepare("SELECT created, title, params, body FROM report_archive WHERE id = ?1")?
        .query_map([id], |r| {
            Ok(Stored {
                created: r.get(0)?,
                title: r.get(1)?,
                params: r.get(2)?,
                body: r.get(3)?,
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let Some(stored) = found.into_iter().next() else {
        return Err(Error("Примірника немає в архіві.".into()));
    };
    Ok(ArchiveCopy {
        id,
        created: stored.created,
        title: stored.title,
        params: stored.params,
        rows: serde_json::from_str(&stored.body)?,
    })
}

/// Вилучає лише вибраний примірник; облікові записи не чіпає.
pub fn archive_remove(c: &Connection, id: i64) -> Result<()> {
    let removed = c.execute("DELETE FROM report_archive WHERE id = ?1", [id])?;
    if removed != 1 {
        return Err(Error("Примірника немає в архіві.".into()));
    }
    Ok(())
}
