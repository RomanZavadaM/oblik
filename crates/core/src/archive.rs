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

/// Новіші примірники першими.
pub fn report_archive(c: &Connection) -> Result<Vec<ArchiveItem>> {
    let found = c
        .prepare("SELECT id, created, title, lines FROM report_archive ORDER BY id DESC")?
        .query_map([], |r| {
            Ok(ArchiveItem {
                id: r.get(0)?,
                created: r.get(1)?,
                title: r.get(2)?,
                lines: r.get(3)?,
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
