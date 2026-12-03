//! Один файл SQLite = одне підприємство.
use crate::{Error, Result};
use rusqlite::{Connection, OpenFlags};
use std::path::Path;

/// Позначка в заголовку файлу, щоб не відкрити чужу базу ("OBLK").
const APP_ID: i64 = 0x4F42_4C4B;

/// Міграції лише додаються в кінець. Номер версії = кількість виконаних.
const MIGRATIONS: &[&str] = &["CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);"];

fn pragma(c: &Connection, name: &str) -> Result<i64> {
    Ok(c.query_row(&format!("PRAGMA {name}"), [], |r| r.get(0))?)
}

fn migrate(c: &mut Connection, migrations: &[&str]) -> Result<()> {
    let done = pragma(c, "user_version")? as usize;
    if done > migrations.len() {
        return Err(Error(
            "Базу створено новішою версією програми. Оновіть програму.".into(),
        ));
    }
    let tx = c.transaction()?;
    for sql in &migrations[done..] {
        tx.execute_batch(sql)?;
    }
    tx.pragma_update(None, "user_version", migrations.len() as i64)?;
    tx.commit()?;
    Ok(())
}

/// Створює нову порожню базу. Наявний файл не перезаписує.
pub fn create(path: &Path) -> Result<()> {
    // create_new: перевірка і створення однією дією
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?;
    let mut c = Connection::open(path)?;
    c.pragma_update(None, "application_id", APP_ID)?;
    migrate(&mut c, MIGRATIONS)
}

/// Перевіряє, що файл є нашою базою, і за потреби оновлює її структуру.
/// Перед оновленням структури поруч із базою зберігається копія.
pub fn verify(path: &Path) -> Result<()> {
    upgrade(path, MIGRATIONS)
}

fn open_own(path: &Path) -> Result<Connection> {
    if !path.is_file() {
        return Err(Error(format!("Файл бази не знайдено: {}", path.display())));
    }
    let c = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    if pragma(&c, "application_id")? != APP_ID {
        return Err(Error("Це не база цієї програми.".into()));
    }
    Ok(c)
}

fn upgrade(path: &Path, migrations: &[&str]) -> Result<()> {
    let mut c = open_own(path)?;
    let done = pragma(&c, "user_version")? as usize;
    if done == migrations.len() {
        return Ok(());
    }
    if done < migrations.len() {
        let copy = path.with_extension(format!("v{done}-копія.oblik"));
        // копія від попередньої невдалої спроби вже містить стан до оновлення
        if !copy.exists() {
            copy_into(&c, &copy)?;
        }
    }
    migrate(&mut c, migrations)
}

fn copy_into(source: &Connection, target: &Path) -> Result<()> {
    let target = target
        .to_str()
        .ok_or_else(|| Error("Недопустимий шлях копії.".into()))?;
    source.execute("VACUUM INTO ?1", [target])?;
    Ok(())
}

/// Цілісна копія бази, навіть якщо вона зараз відкрита.
pub fn backup(source: &Path, target: &Path) -> Result<()> {
    verify(source)?;
    if target.exists() {
        return Err(Error("Файл копії вже існує. Виберіть іншу назву.".into()));
    }
    copy_into(&open_own(source)?, target)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version(path: &Path) -> i64 {
        pragma(&Connection::open(path).unwrap(), "user_version").unwrap()
    }

    #[test]
    fn upgrade_keeps_a_copy_of_the_old_state() {
        let d = tempfile::tempdir().unwrap();
        let db = d.path().join("a.oblik");
        create(&db).unwrap();
        let next = [MIGRATIONS[0], "CREATE TABLE t (x);"];
        upgrade(&db, &next).unwrap();
        assert_eq!(version(&db), 2);
        let copy = d.path().join("a.v1-копія.oblik");
        assert_eq!(version(&copy), 1);
    }

    #[test]
    fn failed_upgrade_leaves_base_unchanged() {
        let d = tempfile::tempdir().unwrap();
        let db = d.path().join("a.oblik");
        create(&db).unwrap();
        let broken = [MIGRATIONS[0], "CREATE TABLE t (x);", "це не SQL"];
        assert!(upgrade(&db, &broken).is_err());
        assert_eq!(version(&db), 1);
        let tables: i64 = Connection::open(&db)
            .unwrap()
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE name = 't'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(tables, 0);
    }

    #[test]
    fn base_from_newer_program_is_refused_and_untouched() {
        let d = tempfile::tempdir().unwrap();
        let db = d.path().join("a.oblik");
        create(&db).unwrap();
        Connection::open(&db)
            .unwrap()
            .pragma_update(None, "user_version", 99)
            .unwrap();
        assert!(verify(&db).is_err());
        assert_eq!(version(&db), 99);
    }
}
