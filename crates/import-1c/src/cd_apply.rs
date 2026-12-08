//! Дія програми: документи, введені в Oblik, записати й провести в КОПІЇ файла `.1CD`
//! або скасувати їх проведення. Перед записом робиться копія файла.
use super::export::sql;
use super::Database;
use oblik_storage::rusqlite::Connection;
use std::io;
use std::path::{Path, PathBuf};

/// Що вийшло.
#[derive(Debug, Default)]
pub struct Applied {
    /// Копія файла 1С, зроблена перед записом; порожньо, якщо писати було нічого.
    pub backup: String,
    /// (документ, що з ним сталося)
    pub lines: Vec<(String, String)>,
}

/// Назва документа для звіту; без неї — початок посилання.
pub(super) fn title(base: &Connection, id: &[u8]) -> String {
    base.query_row("SELECT text FROM ref WHERE id = ?1", [id], |r| r.get(0))
        .unwrap_or_else(|_| id.iter().take(4).map(|b| format!("{b:02x}")).collect())
}

fn backup_of(file: &Path) -> io::Result<PathBuf> {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let mut name = file.as_os_str().to_owned();
    name.push(format!(".before-oblik-{seconds}"));
    let target = PathBuf::from(name);
    std::fs::copy(file, &target)?;
    prune(file, 2)?;
    Ok(target)
}

/// Прибирає давніші копії цього файла, зроблені тут же; чужих файлів не чіпає.
fn prune(file: &Path, keep: usize) -> io::Result<()> {
    let (Some(folder), Some(name)) = (file.parent(), file.file_name().and_then(|n| n.to_str()))
    else {
        return Ok(());
    };
    let prefix = format!("{name}.before-oblik-");
    let mut copies: Vec<(u64, PathBuf)> = std::fs::read_dir(folder)?
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let seconds = entry
                .file_name()
                .to_str()?
                .strip_prefix(&prefix)?
                .parse()
                .ok()?;
            Some((seconds, entry.path()))
        })
        .collect();
    copies.sort_by(|a, b| b.cmp(a));
    for (_, old) in copies.into_iter().skip(keep) {
        std::fs::remove_file(old)?;
    }
    Ok(())
}

/// `undo` — скасувати проведення; інакше записати й провести.
pub fn apply(file: &Path, base: &Path, undo: bool) -> io::Result<Applied> {
    let base = oblik_storage::open(base).map_err(|e| io::Error::other(e.to_string()))?;
    let own: i64 = base
        .query_row("SELECT count(*) FROM own_doc", [], |r| r.get(0))
        .map_err(sql)?;
    if own == 0 {
        return Ok(Applied::default());
    }
    // спершу переконатися, що файл вільний (1С закрита) і це файлова база
    drop(Database::open_rw(file)?);
    let backup = backup_of(file)?.display().to_string();
    let mut db = Database::open_rw(file)?;
    let mut lines = Vec::new();
    if undo {
        lines = db.unpost_documents(&base)?;
    } else {
        for moved in db.export_documents(&base)? {
            if let Err(why) = moved.result {
                // вже перенесений раніше — не помилка
                if !why.contains("перенесений") {
                    lines.push((moved.number, why));
                }
            }
        }
        lines.extend(db.post_documents(&base)?);
    }
    Ok(Applied { backup, lines })
}

#[cfg(test)]
mod tests {
    use super::*;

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
        prune(&file, 2).unwrap();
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
