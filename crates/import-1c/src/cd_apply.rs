//! Дія програми: документи, введені в Oblik, записати й провести в КОПІЇ файла `.1CD`
//! або скасувати їх проведення. Перед записом робиться копія файла.
use super::export::sql;
use super::Database;
use oblik_storage::rusqlite::Connection;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{self, Seek};
use std::path::{Path, PathBuf};

/// Що вийшло.
#[derive(Debug, Default)]
pub struct Applied {
    /// Копія файла 1С, зроблена перед записом; порожньо, якщо писати було нічого.
    pub backup: String,
    pub completed: usize,
    /// (документ, що з ним сталося)
    pub lines: Vec<(String, String)>,
}

/// Назва документа для звіту; без неї — початок посилання.
pub(super) fn title(base: &Connection, id: &[u8]) -> String {
    base.query_row("SELECT text FROM ref WHERE id = ?1", [id], |r| r.get(0))
        .unwrap_or_else(|_| id.iter().take(4).map(|b| format!("{b:02x}")).collect())
}

fn copy_once(source: &mut std::fs::File, target: &Path) -> io::Result<()> {
    source.rewind()?;
    let expected = source.metadata()?.len();
    let mut out = std::fs::File::create_new(target)?;
    let result = io::copy(source, &mut out).and_then(|written| {
        if written != expected || out.metadata()?.len() != expected {
            return Err(io::Error::other("Неповна резервна копія."));
        }
        out.sync_all()
    });
    drop(out);
    if result.is_err() {
        let _ = std::fs::remove_file(target);
    }
    result
}

/// Повертає вміст файла 1С до стану резервної копії. Викликається, коли запис обірвався:
/// відбиток у базі Oblik тоді не оновлено, тож без повернення файл лишився б
/// напівзаписаним, а наступна дія відхилилась би як «База змінилася».
fn restore_from(target: &mut std::fs::File, backup: &Path) -> io::Result<()> {
    let mut source = std::fs::File::open(backup)?;
    let expected = source.metadata()?.len();
    target.rewind()?;
    let written = io::copy(&mut source, target)?;
    if written != expected {
        return Err(io::Error::other("Резервну копію прочитано не повністю."));
    }
    target.set_len(expected)?;
    target.sync_all()?;
    if target.metadata()?.len() != expected {
        return Err(io::Error::other(
            "Розмір файла після повернення не збігається.",
        ));
    }
    target.rewind()
}

fn backup_of(file: &Path, db: &mut Database) -> io::Result<PathBuf> {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let mut name = file.as_os_str().to_owned();
    name.push(format!(".before-oblik-{seconds}"));
    let target = PathBuf::from(name);
    copy_once(&mut db.file, &target)?;
    prune(file, seconds)?;
    Ok(target)
}

/// Прибирає давніші копії цього файла, зроблені тут же; чужих файлів не чіпає.
fn prune(file: &Path, current: u64) -> io::Result<()> {
    let (Some(folder), Some(name)) = (file.parent(), file.file_name().and_then(|n| n.to_str()))
    else {
        return Ok(());
    };
    let folder = if folder.as_os_str().is_empty() {
        Path::new(".")
    } else {
        folder
    };
    let prefix = format!("{name}.before-oblik-");
    let mut copies: Vec<(u64, PathBuf)> = std::fs::read_dir(folder)?
        .filter_map(|entry| {
            let entry = entry.ok()?;
            if !entry.file_type().ok()?.is_file() {
                return None;
            }
            let filename = entry.file_name();
            let suffix = filename.to_str()?.strip_prefix(&prefix)?;
            let seconds = suffix.parse::<u64>().ok()?;
            // Після зміни годинника поточний резерв може мати найменшу мітку.
            if seconds == current || seconds.to_string() != suffix {
                return None;
            }
            Some((seconds, entry.path()))
        })
        .collect();
    copies.sort_by(|a, b| b.cmp(a));
    for (_, old) in copies.into_iter().skip(1) {
        std::fs::remove_file(old)?;
    }
    Ok(())
}

// Назва з того самого довідника, за яким перевіряємо підприємство.
// Якщо назви немає, залишаємо повний ідентифікатор для розрізнення.
fn company_label(base: &Connection, raw: &str) -> io::Result<String> {
    let Ok(input) = serde_json::from_str::<serde_json::Value>(raw) else {
        return Ok(String::new());
    };
    let Some(text) = input.get("organization").and_then(|v| v.as_str()) else {
        return Ok(String::new());
    };
    let Some(id) = super::export::hex_bytes(text) else {
        return Ok(String::new());
    };
    let name: Option<String> = base
        .query_row(
            "SELECT CASE WHEN count(*)=1 THEN max(r.text) END
             FROM ref r JOIN object o ON o.id=r.id
             JOIN src_table s ON s.id=o.table_id
             WHERE r.id=?1 AND s.name='Организации'",
            [&id],
            |r| r.get(0),
        )
        .map_err(sql)?;
    let title = name.as_deref().unwrap_or("").trim();
    let display = if title.is_empty() { text } else { title };
    Ok(format!(" · {display}"))
}

// Лише заголовки власних документів з відповідником у схемі 1С.
fn candidates(base: &Connection) -> io::Result<Vec<(String, String)>> {
    let mut query = base
        .prepare(
            "SELECT hex(d.id), coalesce(nullif(r.text,''),d.form), d.saved, d.form, d.input
             FROM main.own_doc d JOIN object o ON o.id=d.id
             JOIN src_table s ON s.id=o.table_id AND s.name=d.form
             LEFT JOIN ref r ON r.id=d.id
             WHERE length(d.id)=16 AND d.id<>zeroblob(16)
               AND s.sql_name GLOB 'Document[0-9]*'
               AND substr(s.sql_name,9) NOT GLOB '*[^0-9]*'
             ORDER BY d.saved DESC, d.rowid DESC",
        )
        .map_err(sql)?;
    let mut rows = query.query([]).map_err(sql)?;
    let mut list = Vec::new();
    while let Some(row) = rows.next().map_err(sql)? {
        let id: String = row.get(0).map_err(sql)?;
        let name: String = row.get(1).map_err(sql)?;
        let saved: String = row.get(2).map_err(sql)?;
        let input: String = row.get(4).map_err(sql)?;
        let company = company_label(base, &input)?;
        let label = format!("{name}{company} · {saved} · {}", &id[..8]);
        // Дві правки можуть мати однаковий час з точністю до секунди.
        // Ця мітка живе лише між відкриттям діалогу й підтвердженням.
        let form: String = row.get(3).map_err(sql)?;
        let mut stamp = DefaultHasher::new();
        (&id, &label, form, input).hash(&mut stamp);
        list.push((format!("{id}:{:016x}", stamp.finish()), label));
    }
    Ok(list)
}

pub fn export_choices(path: &Path) -> io::Result<Vec<(String, String)>> {
    let base = oblik_storage::open(path).map_err(|e| io::Error::other(e.to_string()))?;
    oblik_storage::objects(&base).map_err(|e| io::Error::other(e.to_string()))?;
    candidates(&base)
}

// Тимчасове подання тільки для окремого з’єднання експорту.
// Запис, проведення та скасування бачать один перелік документів.
fn restrict(base: &Connection, ids: &[String]) -> io::Result<()> {
    let choices = candidates(base)?;
    let mut allowed = std::collections::HashSet::new();
    for (key, _) in choices {
        allowed.insert(key);
    }
    if ids.is_empty() {
        return Err(io::Error::other("Перевірте вибір документів для 1С."));
    }
    if ids.iter().any(|key| !allowed.remove(key)) {
        let message = "Вибрані документи змінилися. Відкрийте список 1С знову.";
        return Err(io::Error::other(message));
    }
    base.execute_batch("CREATE TEMP TABLE picked_1c (id TEXT PRIMARY KEY)")
        .map_err(sql)?;
    for key in ids {
        let id = key.split_once(':').map_or(key.as_str(), |pair| pair.0);
        base.execute("INSERT INTO picked_1c VALUES (?1)", [id])
            .map_err(sql)?;
    }
    base.execute_batch(
        "CREATE TEMP VIEW own_doc AS
         SELECT d.rowid AS rowid, d.* FROM main.own_doc d
         JOIN picked_1c p ON p.id=hex(d.id)",
    )
    .map_err(sql)
}

pub fn apply_selected(
    file: &Path,
    base_path: &Path,
    undo: bool,
    ids: &[String],
) -> io::Result<Applied> {
    let base = oblik_storage::open(base_path).map_err(|e| io::Error::other(e.to_string()))?;
    oblik_storage::objects(&base).map_err(|e| io::Error::other(e.to_string()))?;
    // Після успіху зберігаємо новий відбиток. Вибірка існує лише в цьому з’єднанні.
    let snapshot = base.unchecked_transaction().map_err(sql)?;
    restrict(&snapshot, ids)?;
    let result = apply_open(file, &snapshot, undo)?;
    snapshot.commit().map_err(sql)?;
    Ok(result)
}

/// `undo` — скасувати проведення; інакше записати й провести.
pub fn apply(file: &Path, base: &Path, undo: bool) -> io::Result<Applied> {
    let base = oblik_storage::open(base).map_err(|e| io::Error::other(e.to_string()))?;
    apply_open(file, &base, undo)
}

// Перевіряємо всі явно вказані підприємства до резервування та запису.
// Збіг назв не є підставою вважати два підприємства одним і тим самим.
fn check_companies(
    base: &Connection,
    mut active_matches: impl FnMut(&str, &[u8]) -> io::Result<usize>,
) -> io::Result<()> {
    let mut query = base.prepare("SELECT input FROM own_doc").map_err(sql)?;
    let mut rows = query.query([]).map_err(sql)?;
    let mut checked = std::collections::HashSet::new();
    let invalid = || io::Error::other("Перевірте підприємство у вибраних документах.");
    while let Some(row) = rows.next().map_err(sql)? {
        let raw: String = row.get(0).map_err(sql)?;
        let input: serde_json::Value = serde_json::from_str(&raw).map_err(|_| invalid())?;
        let fields = input.as_object().ok_or_else(invalid)?;
        let Some(company) = fields.get("organization") else {
            continue;
        };
        let text = company.as_str().ok_or_else(invalid)?;
        if text.is_empty() {
            continue;
        }
        let id = super::export::hex_bytes(text).ok_or_else(invalid)?;
        let key = super::export::stored(&id).ok_or_else(invalid)?;
        if key == [0; 16] {
            return Err(invalid());
        }
        if !checked.insert(key) {
            continue;
        }
        let table: String = base
            .query_row(
                "SELECT s.sql_name FROM object o JOIN src_table s ON s.id=o.table_id
                 WHERE o.id=?1 AND s.name='Организации'",
                [&id],
                |r| r.get(0),
            )
            .map_err(|_| invalid())?;
        let target = format!("_{}", table.to_uppercase().replace('.', "_"));
        if active_matches(&target, &key)? != 1 {
            let reason = "У копії 1С не знайдено однозначного активного підприємства.";
            return Err(io::Error::other(reason));
        }
    }
    Ok(())
}

fn check_target(db: &mut Database, base: &Connection) -> io::Result<()> {
    let tables = db.tables()?;
    check_companies(base, |target, key| {
        let Some(table) = tables.iter().find(|t| t.name == target) else {
            return Ok(0);
        };
        let records = db.matching(table, "_IDRREF", key)?;
        let active = records
            .iter()
            .filter(|r| super::clone::value(table, r, "_MARKED") == Some(&[0][..]))
            .count();
        Ok(active)
    })
}

fn apply_open(file: &Path, base: &Connection, undo: bool) -> io::Result<Applied> {
    let own: i64 = base
        .query_row("SELECT count(*) FROM own_doc", [], |r| r.get(0))
        .map_err(sql)?;
    if own == 0 {
        return Ok(Applied::default());
    }
    // Не прив’язуємо стару базу або імпорт .dt до довільного файла заднім числом.
    let expected = super::Revision::load(base)?;
    let mut db = Database::open_current(file, expected)?;
    check_target(&mut db, base)?;
    // На Windows утримуємо заборону стороннього запису також під час копіювання.
    let backup_path = backup_of(file, &mut db)?;
    let backup = backup_path.display().to_string();
    let mut completed = 0;
    let batch = run_batch(&mut db, base, undo, &mut completed);
    let lines = batch.and_then(|lines| {
        db.revision()?.save(base)?;
        Ok(lines)
    });
    let lines = lines.map_err(|error| {
        // Усе або нічого: файл повертаємо до стану перед записом.
        let outcome = match restore_from(&mut db.file, &backup_path) {
            Ok(()) => "Файл 1С повернуто до стану до запису.".to_string(),
            Err(why) => format!(
                "Файл 1С повернути НЕ вдалося ({why}); відновіть його з резервної копії вручну."
            ),
        };
        io::Error::new(
            error.kind(),
            format!("Запис перервано. {outcome} Резервна копія: {backup}. Причина: {error}"),
        )
    })?;
    Ok(Applied {
        backup,
        completed,
        lines,
    })
}

fn run_batch(
    db: &mut Database,
    base: &Connection,
    undo: bool,
    completed: &mut usize,
) -> io::Result<Vec<(String, String)>> {
    let mut lines = Vec::new();
    if undo {
        lines = db.unpost_counted(base, completed)?;
    } else {
        // Зіставляємо за ID, навіть якщо назви документів однакові.
        let mut ready = Vec::new();
        for moved in db.export_documents(base)? {
            if let Some(id) = moved.ready {
                let status = if moved.result.is_ok() {
                    super::post::Transfer::Inserted
                } else {
                    super::post::Transfer::Existing
                };
                ready.push((id, status));
            } else if let Err(why) = moved.result {
                lines.push((moved.number, format!("не перенесено — {why}")));
            }
        }
        lines.extend(db.post_ids(base, ready, completed)?);
    }
    db.file.sync_all()?;
    Ok(lines)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn company_status_in_binary_copy_is_checked_before_backup() {
        let c = Connection::open_in_memory().unwrap();
        c.execute_batch(
            "CREATE TABLE settings(key TEXT PRIMARY KEY, value TEXT);
             CREATE TABLE own_doc(input);
             CREATE TABLE object(id,table_id);
             CREATE TABLE src_table(id,name,sql_name);
             INSERT INTO src_table VALUES (7,'Организации','Reference42');
             INSERT INTO object VALUES (X'0102030405060708090a0b0c0d0e0f10',7);
             INSERT INTO own_doc VALUES ('{\"organization\":\"0102030405060708090a0b0c0d0e0f10\"}');",
        )
        .unwrap();
        let (dir, path) = crate::cd::clone::tests::company_file(0);
        let mut db = Database::open_rw(&path).unwrap();
        check_target(&mut db, &c).unwrap();
        drop(db);
        drop(dir);

        let (dir, path) = crate::cd::clone::tests::company_file(1);
        let before = std::fs::read(&path).unwrap();
        let (reader, version) = Database::open_snapshot(&path).unwrap();
        drop(reader);
        version.save(&c).unwrap();
        for undo in [false, true] {
            let err = apply_open(&path, &c, undo).unwrap_err();
            assert!(err.to_string().contains("активного підприємства"));
            assert_eq!(std::fs::read(&path).unwrap(), before);
            assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
        }
    }

    #[test]
    fn company_check_requires_one_active_match() {
        let c = Connection::open_in_memory().unwrap();
        c.execute_batch(
            "CREATE TABLE own_doc(input);
             CREATE TABLE object(id,table_id);
             CREATE TABLE src_table(id,name,sql_name);
             INSERT INTO src_table VALUES (7,'Организации','Reference42');
             INSERT INTO object VALUES (X'0102030405060708090a0b0c0d0e0f10',7);
             INSERT INTO own_doc VALUES ('{}'), ('{\"organization\":\"\"}');",
        )
        .unwrap();
        check_companies(&c, |_, _| panic!("Не підставляти підприємство")).unwrap();
        let add = "INSERT INTO own_doc VALUES (?1)";
        let doc = r#"{"organization":"0102030405060708090a0b0c0d0e0f10"}"#;
        c.execute(add, [doc]).unwrap();
        c.execute(add, [doc]).unwrap();
        let mut count = 0;
        check_companies(&c, |table, key| {
            count += 1;
            assert_eq!(table, "_REFERENCE42");
            assert_eq!(key[0], 9);
            Ok(1)
        })
        .unwrap();
        assert_eq!(count, 1);
        assert!(check_companies(&c, |_, _| Ok(0)).is_err());
        assert!(check_companies(&c, |_, _| Ok(2)).is_err());
        c.execute(add, [r#"{"organization":"bad"}"#]).unwrap();
        assert!(check_companies(&c, |_, _| Ok(1)).is_err());
    }

    #[test]
    fn selection_distinguishes_companies_and_rechecks_titles() {
        let c = Connection::open_in_memory().unwrap();
        c.execute_batch(
            "CREATE TABLE own_doc(id,form,input,saved);
             CREATE TABLE object(id,table_id);
             CREATE TABLE src_table(id,name,sql_name);
             CREATE TABLE ref(id,text);
             INSERT INTO src_table VALUES (1,'receipt','Document12'),
                 (2,'Организации','Reference42');
             INSERT INTO object VALUES (randomblob(16),2),(randomblob(16),2);
             INSERT INTO ref SELECT id,'Company '||rowid FROM object ORDER BY rowid;
             INSERT INTO own_doc SELECT randomblob(16),'receipt',
                 json_object('organization',hex(id)),'1' FROM object ORDER BY rowid;
             INSERT INTO object SELECT id,1 FROM own_doc;",
        )
        .unwrap();
        let list = candidates(&c).unwrap();
        assert_eq!(list.len(), 2);
        assert!(list[0].1.contains(" · Company 2 · "));
        assert!(list[1].1.contains(" · Company 1 · "));
        c.execute("UPDATE ref SET text='New' WHERE rowid=2", [])
            .unwrap();
        assert!(restrict(&c, std::slice::from_ref(&list[0].0)).is_err());
        let current = candidates(&c).unwrap();
        assert!(current[0].1.contains(" · New · "));
        assert_eq!(current[1], list[1]);
    }

    #[test]
    fn selection_excludes_internal_records() {
        let c = Connection::open_in_memory().unwrap();
        c.execute_batch(
            "CREATE TABLE own_doc(id,form,input,saved);
             CREATE TABLE object(id,table_id);
             CREATE TABLE src_table(id,name,sql_name);
             CREATE TABLE ref(id,text);
             INSERT INTO src_table VALUES (1,'receipt','Document12'),
                 (2,'hours','Hours'),(3,'line','Document12.VT1');
             INSERT INTO own_doc VALUES (randomblob(16),'receipt','{}','1'),
                 (randomblob(16),'receipt','{}','2'),(randomblob(16),'hours','{}','3'),
                 (randomblob(16),'line','{}','4');
             INSERT INTO object SELECT d.id,s.id FROM own_doc d JOIN src_table s ON s.name=d.form;",
        )
        .unwrap();
        let list = candidates(&c).unwrap();
        assert_eq!(list.len(), 2);
        assert!(restrict(&c, &[]).is_err());
        assert!(restrict(&c, &["unknown".into()]).is_err());
        c.execute_batch("SAVEPOINT deletion; DELETE FROM own_doc WHERE saved='2';")
            .unwrap();
        assert!(restrict(&c, std::slice::from_ref(&list[0].0)).is_err());
        c.execute_batch("ROLLBACK TO deletion; RELEASE deletion;")
            .unwrap();
        let chosen = list[0].0.clone();
        assert!(restrict(&c, &[chosen.clone(), chosen.clone()]).is_err());
        let change = "UPDATE own_doc SET input=?1 WHERE saved=?2";
        c.execute(change, ("changed", "2")).unwrap();
        assert!(restrict(&c, std::slice::from_ref(&chosen)).is_err());
        let current = candidates(&c).unwrap();
        assert_ne!(current[0].0, chosen);
        assert_eq!(current[0].1, list[0].1);
        c.execute(change, ("unselected", "1")).unwrap();
        restrict(&c, std::slice::from_ref(&current[0].0)).unwrap();
        let q = "SELECT saved FROM own_doc ORDER BY saved, rowid";
        let saved: String = c.query_row(q, [], |r| r.get(0)).unwrap();
        assert_eq!(saved, "2");
        for (table, expected) in [("own_doc", 1), ("main.own_doc", 4)] {
            let query = format!("SELECT count(*) FROM {table}");
            let n: i64 = c.query_row(&query, [], |r| r.get(0)).unwrap();
            assert_eq!(n, expected);
        }
    }

    #[test]
    fn backup_never_overwrites_an_existing_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sample");
        let backup = dir.path().join("copy");
        std::fs::write(&path, b"first").unwrap();
        let mut source = std::fs::File::open(&path).unwrap();
        source.seek(io::SeekFrom::End(0)).unwrap();
        copy_once(&mut source, &backup).unwrap();
        assert_eq!(std::fs::read(&backup).unwrap(), b"first");
        std::fs::write(&backup, b"keep").unwrap();
        let err = copy_once(&mut source, &backup).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read(&backup).unwrap(), b"keep");
    }

    #[test]
    fn failed_write_restores_the_file_from_backup() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("1Cv8.1CD");
        let backup = dir.path().join("copy");
        std::fs::write(&backup, b"original").unwrap();
        let open = || {
            std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(&path)
                .unwrap()
        };
        // Файл після обірваного запису: довший і коротший за оригінал.
        for broken in [&b"half-written-and-longer"[..], b"abc"] {
            std::fs::write(&path, broken).unwrap();
            let mut file = open();
            restore_from(&mut file, &backup).unwrap();
            drop(file);
            assert_eq!(std::fs::read(&path).unwrap(), b"original");
        }
        // Без резервної копії файл не чіпаємо.
        std::fs::write(&path, b"keep").unwrap();
        let mut file = open();
        assert!(restore_from(&mut file, &dir.path().join("none")).is_err());
        drop(file);
        assert_eq!(std::fs::read(&path).unwrap(), b"keep");
    }

    #[test]
    fn clock_rollback_preserves_current_backup() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("1Cv8.1CD");
        let path = |s: &str| dir.path().join(format!("1Cv8.1CD.before-oblik-{s}"));
        for stamp in ["100", "200", "300", "+1", "001"] {
            std::fs::write(path(stamp), stamp).unwrap();
        }
        std::fs::create_dir(path("400")).unwrap();
        prune(&file, 100).unwrap();
        assert_eq!(std::fs::read(path("100")).unwrap(), b"100");
        assert!(!path("200").exists());
        assert!(path("300").is_file());
        assert!(path("400").is_dir());
        assert!(path("+1").is_file());
        assert!(path("001").is_file());
    }

    #[test]
    fn only_the_two_latest_copies_remain() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("1Cv8.1CD");
        for name in [
            "1Cv8.1CD",
            "1Cv8.1CD.before-oblik-100",
            "1Cv8.1CD.before-oblik-200",
            "1Cv8.1CD.before-oblik-300",
            "1Cv8.1CD.before-oblik-my",
            "other.before-oblik-1",
        ] {
            std::fs::write(dir.path().join(name), name).unwrap();
        }
        prune(&file, 300).unwrap();
        let mut left: Vec<String> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        left.sort();
        assert_eq!(
            left,
            [
                "1Cv8.1CD",
                "1Cv8.1CD.before-oblik-200",
                "1Cv8.1CD.before-oblik-300",
                "1Cv8.1CD.before-oblik-my",
                "other.before-oblik-1"
            ]
        );
    }

    #[test]
    fn nothing_to_write_means_no_backup_and_no_access_to_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().join("a.oblik");
        oblik_storage::create(&base).unwrap();
        let file = dir.path().join("1Cv8.1CD");
        let done = apply(&file, &base, false).unwrap();
        assert!(done.backup.is_empty() && done.lines.is_empty());
        assert!(!file.exists());
    }
}
