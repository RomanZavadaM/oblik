//! Варіанти звітів належать відкритій базі. Зберігаємо параметри, а не проводки.
use oblik_storage::rusqlite::Connection;
use oblik_storage::{Error, Result};

const PREFIX: &str = "report.v1.";

/// Назва, попереднє значення та нове значення. Перевіряємо попереднє
/// значення, щоб застаріле вікно не переписало новіші налаштування.
pub type PresetChange = (String, Option<String>, Option<String>);

pub fn report_presets(
    c: &Connection,
    change: Option<PresetChange>,
) -> Result<Vec<(String, String)>> {
    let tx = c.unchecked_transaction()?;
    if let Some((name, old, new)) = change {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 100 {
            return Err(Error("Вкажіть назву до 100 символів.".into()));
        }
        let key = format!("{PREFIX}{name}");
        if let Some(text) = &new {
            let valid = serde_json::from_str::<serde_json::Value>(text)?.is_object();
            if text.len() > 65536 || !valid {
                return Err(Error("Перевірте налаштування звіту.".into()));
            }
        }
        let changed = match (old, new) {
            (None, Some(value)) => tx.execute(
                "INSERT OR IGNORE INTO settings(key,value) VALUES (?1,?2)",
                (key, value),
            )?,
            (Some(expected), Some(value)) => tx.execute(
                "UPDATE settings SET value=?3 WHERE key=?1 AND value=?2",
                (key, expected, value),
            )?,
            (Some(expected), None) => tx.execute(
                "DELETE FROM settings WHERE key=?1 AND value=?2",
                (key, expected),
            )?,
            (None, None) => 0,
        };
        if changed != 1 {
            return Err(Error(
                "Список звітів змінився. Відкрийте його знову.".into(),
            ));
        }
    }
    let result = tx
        .prepare("SELECT key,value FROM settings WHERE key GLOB 'report.v1.*' ORDER BY key")?
        .query_map([], |r| {
            let key: String = r.get(0)?;
            Ok((key[PREFIX.len()..].to_owned(), r.get::<_, String>(1)?))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    tx.commit()?;
    Ok(result)
}
