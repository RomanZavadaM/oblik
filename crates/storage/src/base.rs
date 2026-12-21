//! Один файл SQLite = одне підприємство.
use crate::{Error, Result};
use rusqlite::{Connection, OpenFlags};
use std::path::Path;

/// Позначка в заголовку файлу, щоб не відкрити чужу базу ("OBLK").
const APP_ID: i64 = 0x4F42_4C4B;

/// Міграції лише додаються в кінець. Номер версії = кількість виконаних.
const MIGRATIONS: &[&str] = &[
    "CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);",
    // Дані, перенесені з 1С (таблиці t<id>), і ядро обліку: рахунки та проводки
    "CREATE TABLE src_table (id INTEGER PRIMARY KEY, sql_name TEXT NOT NULL UNIQUE,
         name TEXT NOT NULL, title TEXT NOT NULL, kind TEXT NOT NULL, rows INTEGER NOT NULL);
     CREATE TABLE src_column (table_id INTEGER NOT NULL, pos INTEGER NOT NULL,
         field TEXT NOT NULL, name TEXT NOT NULL, title TEXT NOT NULL,
         kind TEXT NOT NULL, scale INTEGER NOT NULL, PRIMARY KEY (table_id, pos));
     CREATE TABLE ref (id BLOB PRIMARY KEY, text TEXT NOT NULL) WITHOUT ROWID;
     CREATE TABLE account (id BLOB PRIMARY KEY, code TEXT NOT NULL, title TEXT NOT NULL,
         parent BLOB, ord TEXT NOT NULL, off_balance INTEGER NOT NULL);
     CREATE TABLE entry (id INTEGER PRIMARY KEY, period TEXT NOT NULL, doc BLOB,
         line INTEGER NOT NULL, dt BLOB, ct BLOB, amount INTEGER NOT NULL,
         qty_dt INTEGER, qty_ct INTEGER, org BLOB, note TEXT, active INTEGER NOT NULL);
     CREATE TABLE entry_dim (doc BLOB, line INTEGER NOT NULL, side INTEGER NOT NULL,
         kind BLOB, value);",
    // документи, введені в програмі: що саме ввів користувач
    "CREATE TABLE own_doc (id BLOB PRIMARY KEY, form TEXT NOT NULL, input TEXT NOT NULL,
         saved TEXT NOT NULL);",
    // податкове призначення сторін проводки: партії товарів розділені й за ним
    "ALTER TABLE entry ADD COLUMN tax_dt BLOB;
     ALTER TABLE entry ADD COLUMN tax_ct BLOB;",
    // у якій таблиці лежить об'єкт: за цим кожне посилання веде в картку
    "CREATE TABLE object (id BLOB PRIMARY KEY, table_id INTEGER NOT NULL) WITHOUT ROWID;",
    // друкована форма, виправлена вручну: що вийшло з даних і що з цього зробив користувач
    "CREATE TABLE print_edit (doc BLOB NOT NULL, form TEXT NOT NULL, html TEXT NOT NULL,
         source TEXT NOT NULL, saved TEXT NOT NULL, PRIMARY KEY (doc, form)) WITHOUT ROWID;",
    // облікова політика, для якої в 1С немає ряду з датою: значення «діє з»
    "CREATE TABLE param (section TEXT NOT NULL, series TEXT NOT NULL, since TEXT NOT NULL,
         field TEXT NOT NULL, value TEXT NOT NULL,
         PRIMARY KEY (section, series, since, field)) WITHOUT ROWID;",
    // режим роботи з датою дії та фактичний табель по днях
    "CREATE TABLE regime (employee BLOB NOT NULL, since TEXT NOT NULL, kind TEXT NOT NULL,
         hours TEXT NOT NULL, work INTEGER NOT NULL, rest INTEGER NOT NULL,
         PRIMARY KEY (employee, since)) WITHOUT ROWID;
     CREATE TABLE timesheet (employee BLOB NOT NULL, date TEXT NOT NULL, code TEXT NOT NULL,
         minutes INTEGER NOT NULL, night INTEGER NOT NULL, evening INTEGER NOT NULL,
         overtime INTEGER NOT NULL, planned INTEGER NOT NULL,
         PRIMARY KEY (employee, date)) WITHOUT ROWID;",
    // тривала відсутність: проміжок без кінцевої дати триває донині
    "CREATE TABLE absence (employee BLOB NOT NULL, since TEXT NOT NULL, till TEXT NOT NULL,
         code TEXT NOT NULL, basis TEXT NOT NULL, PRIMARY KEY (employee, since)) WITHOUT ROWID;",
    // кадрові накази; AUTOINCREMENT — щоб номер вилученого не дістався новому разом із правками друку
    "CREATE TABLE hr_order (id INTEGER PRIMARY KEY AUTOINCREMENT, kind TEXT NOT NULL,
         number TEXT NOT NULL, date TEXT NOT NULL, ground TEXT NOT NULL, basis TEXT NOT NULL);
     CREATE TABLE hr_item (order_id INTEGER NOT NULL, line INTEGER NOT NULL,
         employee BLOB NOT NULL, since TEXT NOT NULL, till TEXT NOT NULL,
         PRIMARY KEY (order_id, line)) WITHOUT ROWID;
     CREATE INDEX hr_item_employee ON hr_item (employee);",
    // прийняття на роботу: усе, з чого створено працівника
    "ALTER TABLE hr_item ADD COLUMN person BLOB;
     ALTER TABLE hr_item ADD COLUMN new_person INTEGER NOT NULL DEFAULT 0;
     ALTER TABLE hr_item ADD COLUMN full_name TEXT NOT NULL DEFAULT '';
     ALTER TABLE hr_item ADD COLUMN tax_code TEXT NOT NULL DEFAULT '';
     ALTER TABLE hr_item ADD COLUMN birth TEXT NOT NULL DEFAULT '';
     ALTER TABLE hr_item ADD COLUMN position TEXT NOT NULL DEFAULT '';
     ALTER TABLE hr_item ADD COLUMN department BLOB;
     ALTER TABLE hr_item ADD COLUMN salary TEXT NOT NULL DEFAULT '';",
    // прийнятий, уже заведений у 1С: наказ його записів не створює й не вилучає
    "ALTER TABLE hr_item ADD COLUMN linked INTEGER NOT NULL DEFAULT 0;",
    // зміни регістрів 1С з облікової політики — щоб повторити їх у новій базі
    "CREATE TABLE policy_log (id INTEGER PRIMARY KEY, entry TEXT NOT NULL);",
    // підсумований облік: обліковий період у місяцях; 0 — звичайний облік
    "ALTER TABLE regime ADD COLUMN period INTEGER NOT NULL DEFAULT 0;",
    // валюта, валютна та податкова суми сторін проводки
    "ALTER TABLE entry ADD COLUMN cur_dt BLOB;
     ALTER TABLE entry ADD COLUMN cur_ct BLOB;
     ALTER TABLE entry ADD COLUMN fx_dt INTEGER;
     ALTER TABLE entry ADD COLUMN fx_ct INTEGER;
     ALTER TABLE entry ADD COLUMN nu_dt INTEGER;
     ALTER TABLE entry ADD COLUMN nu_ct INTEGER;",
    // архів сформованих звітів: збережені рядки, а не параметри для перерахунку
    "CREATE TABLE report_archive (id INTEGER PRIMARY KEY AUTOINCREMENT, created TEXT NOT NULL,
     title TEXT NOT NULL, params TEXT NOT NULL, body TEXT NOT NULL, lines INTEGER NOT NULL);",
    // роль колонок регістрів у конфігурації: dimension, resource, attribute
    "CREATE TABLE src_role (table_id INTEGER NOT NULL, pos INTEGER NOT NULL, role TEXT NOT NULL,
     PRIMARY KEY (table_id, pos));",
    // описи видів документів з конфігурації: за ними будується форма введення будь-якого виду
    "CREATE TABLE doc_spec (name TEXT PRIMARY KEY, title TEXT NOT NULL, spec TEXT NOT NULL)
     WITHOUT ROWID;",
    // військовий облік: профіль особи з витягів Реєстру, журнал імпортів і знімки значень
    "CREATE TABLE military_profile (person BLOB PRIMARY KEY,
     registry_id TEXT NOT NULL DEFAULT '', account_type TEXT NOT NULL DEFAULT '',
     account_status TEXT NOT NULL DEFAULT '', reservist TEXT NOT NULL DEFAULT '',
     booking TEXT NOT NULL DEFAULT '', booking_until TEXT NOT NULL DEFAULT '',
     deferment_reason TEXT NOT NULL DEFAULT '', deferment_until TEXT NOT NULL DEFAULT '',
     military_rank TEXT NOT NULL DEFAULT '', specialty TEXT NOT NULL DEFAULT '',
     authority TEXT NOT NULL DEFAULT '', service TEXT NOT NULL DEFAULT '',
     source TEXT NOT NULL DEFAULT '', checked TEXT NOT NULL DEFAULT '') WITHOUT ROWID;
     CREATE TABLE military_import (id INTEGER PRIMARY KEY AUTOINCREMENT, kind TEXT NOT NULL,
     file TEXT NOT NULL, sha256 TEXT NOT NULL, imported TEXT NOT NULL, mode TEXT NOT NULL,
     total INTEGER NOT NULL, matched INTEGER NOT NULL, updated INTEGER NOT NULL,
     skipped INTEGER NOT NULL);
     CREATE TABLE military_history (id INTEGER PRIMARY KEY AUTOINCREMENT, person BLOB NOT NULL,
     import_id INTEGER NOT NULL, row_no INTEGER NOT NULL, fingerprint TEXT NOT NULL,
     snapshot TEXT NOT NULL, imported TEXT NOT NULL, UNIQUE (person, fingerprint));",
];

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
    // база може бути зайнята довгим записом (друге вікно програми): чекати, а не відмовляти
    c.busy_timeout(std::time::Duration::from_secs(120))?;
    // залишки рахуються проходом по сотнях тисяч проводок: потрібен більший кеш
    c.pragma_update(None, "cache_size", -200_000)?;
    c.pragma_update(None, "mmap_size", 1_i64 << 30)?;
    Ok(c)
}

/// Відкриває перевірену базу для читання та запису даних.
pub fn open(path: &Path) -> Result<Connection> {
    verify(path)?;
    open_own(path)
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

/// Умовний номер «таблиці» для рахунків плану в переліку об'єктів.
pub const ACCOUNTS: i64 = 0;

/// Перелік усіх об'єктів («що це за посилання») складається один раз для бази.
pub fn objects(c: &Connection) -> Result<()> {
    let built: i64 = c.query_row(
        "SELECT count(*) FROM settings WHERE key = 'objects'",
        [],
        |r| r.get(0),
    )?;
    if built > 0 {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn version(path: &Path) -> i64 {
        pragma(&Connection::open(path).unwrap(), "user_version").unwrap()
    }

    /// Наявні міграції плюс нові.
    fn with(more: &[&'static str]) -> Vec<&'static str> {
        [MIGRATIONS, more].concat()
    }

    #[test]
    fn base_of_the_first_version_is_upgraded() {
        let d = tempfile::tempdir().unwrap();
        let db = d.path().join("old.oblik");
        let c = Connection::open(&db).unwrap();
        c.pragma_update(None, "application_id", APP_ID).unwrap();
        c.execute_batch(MIGRATIONS[0]).unwrap();
        c.pragma_update(None, "user_version", 1).unwrap();
        drop(c);
        verify(&db).unwrap();
        assert_eq!(version(&db), MIGRATIONS.len() as i64);
    }

    #[test]
    fn upgrade_keeps_a_copy_of_the_old_state() {
        let d = tempfile::tempdir().unwrap();
        let db = d.path().join("a.oblik");
        create(&db).unwrap();
        let current = MIGRATIONS.len() as i64;
        upgrade(&db, &with(&["CREATE TABLE t (x);"])).unwrap();
        assert_eq!(version(&db), current + 1);
        let copy = d.path().join(format!("a.v{current}-копія.oblik"));
        assert_eq!(version(&copy), current);
    }

    #[test]
    fn failed_upgrade_leaves_base_unchanged() {
        let d = tempfile::tempdir().unwrap();
        let db = d.path().join("a.oblik");
        create(&db).unwrap();
        let broken = with(&["CREATE TABLE t (x);", "це не SQL"]);
        assert!(upgrade(&db, &broken).is_err());
        assert_eq!(version(&db), MIGRATIONS.len() as i64);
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
