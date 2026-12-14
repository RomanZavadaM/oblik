//! Аналог списку баз у вікні запуску: назва + шлях до файлу.
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Файл-позначка портативної версії поряд із програмою.
const PORTABLE_MARK: &str = "oblik.portable";

/// Тека портативної версії: тека програми, якщо в ній є файл-позначка.
pub fn portable_dir(program_dir: Option<&Path>) -> Option<&Path> {
    program_dir.filter(|dir| dir.join(PORTABLE_MARK).is_file())
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub name: String,
    pub path: PathBuf,
}

pub struct Registry {
    file: PathBuf,
    entries: Vec<Entry>,
}

impl Registry {
    pub fn load(file: impl Into<PathBuf>) -> Result<Self> {
        let file = file.into();
        let entries = match std::fs::read(&file) {
            Ok(bytes) => serde_json::from_slice(&bytes)?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(e) => return Err(e.into()),
        };
        Ok(Self { file, entries })
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn get(&self, name: &str) -> Result<&Entry> {
        self.entries
            .iter()
            .find(|e| e.name == name)
            .ok_or_else(|| Error("Базу не знайдено у списку.".into()))
    }

    /// Перевіряє назву; повертає її без зайвих пробілів.
    pub fn check_name(&self, name: &str) -> Result<String> {
        let name = name.trim();
        if name.is_empty() {
            return Err(Error("Вкажіть назву бази.".into()));
        }
        let lower = name.to_lowercase();
        if self.entries.iter().any(|e| e.name.to_lowercase() == lower) {
            return Err(Error("База з такою назвою вже є у списку.".into()));
        }
        Ok(name.to_string())
    }

    pub fn add(&mut self, name: &str, path: &Path) -> Result<()> {
        let name = self.check_name(name)?;
        // Різні записи шляху можуть вести до одного файла.
        let target = path.canonicalize().ok();
        if self
            .entries
            .iter()
            .any(|e| e.path == path || (target.is_some() && e.path.canonicalize().ok() == target))
        {
            return Err(Error("Цей файл бази вже є у списку.".into()));
        }
        let mut entries = self.entries.clone();
        entries.push(Entry {
            name,
            path: path.to_path_buf(),
        });
        self.save(entries)
    }

    pub fn rename(&mut self, old: &str, new: &str) -> Result<()> {
        self.get(old)?;
        if old == new.trim() {
            return Ok(());
        }
        // зміна лише регістру літер дозволена
        let new = if old.to_lowercase() == new.trim().to_lowercase() {
            new.trim().to_string()
        } else {
            self.check_name(new)?
        };
        let mut entries = self.entries.clone();
        for e in entries.iter_mut().filter(|e| e.name == old) {
            e.name = new.clone();
        }
        self.save(entries)
    }

    /// Лише прибирає зі списку. Файл бази залишається на диску.
    pub fn remove(&mut self, name: &str) -> Result<()> {
        self.get(name)?;
        let mut entries = self.entries.clone();
        entries.retain(|e| e.name != name);
        self.save(entries)
    }

    /// Запис через тимчасовий файл, щоб збій не зіпсував список.
    fn save(&mut self, entries: Vec<Entry>) -> Result<()> {
        if let Some(dir) = self.file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = self.file.with_extension("tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(&entries)?)?;
        std::fs::rename(&tmp, &self.file)?;
        // Показуємо зміни лише після успішної заміни списку на диску.
        self.entries = entries;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn copies_and_manual_relocation() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let list = root.join("bases.json");
        let original = root.join("original.oblik");
        let first = root.join("first.oblik");
        let second = root.join("second.oblik");
        let folder = root.join("other");
        fs::create_dir(&folder).unwrap();
        crate::create(&original).unwrap();
        let bytes = fs::read(&original).unwrap();
        fs::copy(&original, &first).unwrap();
        fs::copy(&original, &second).unwrap();
        let mut r = Registry::load(&list).unwrap();
        r.add("A", &original).unwrap();
        r.add("B", &first).unwrap();
        r.add("C", &second).unwrap();
        let alias = folder.join("..").join("original.oblik");
        assert!(r.add("D", &alias).is_err());

        let moved = folder.join("first.oblik");
        fs::rename(&first, &moved).unwrap();
        let mut r = Registry::load(&list).unwrap();
        assert_eq!(r.entries().len(), 3);
        assert_eq!(r.get("B").unwrap().path, first);
        assert!(!first.exists());
        crate::verify(&moved).unwrap();
        r.remove("B").unwrap();
        r.add("B", &moved).unwrap();
        r.remove("C").unwrap();
        for path in [&original, &moved, &second] {
            assert_eq!(fs::read(path).unwrap(), bytes);
        }
        let mut r = Registry::load(&list).unwrap();
        assert!(r.get("C").is_err());
        r.add("C", &second).unwrap();
        let r = Registry::load(list).unwrap();
        assert_eq!(r.get("A").unwrap().path, original);
        assert_eq!(r.get("B").unwrap().path, moved);
        assert_eq!(r.get("C").unwrap().path, second);
    }

    #[test]
    fn failed_save_keeps_last_list() {
        let dir = tempfile::tempdir().unwrap();
        let list = dir.path().join("bases.json");
        let mut r = Registry::load(&list).unwrap();
        r.add("A", &dir.path().join("a.oblik")).unwrap();
        let before = r.entries().to_vec();
        // Каталог замість тимчасового файла імітує відмову запису.
        fs::create_dir(list.with_extension("tmp")).unwrap();
        assert!(r.rename("A", "B").is_err());
        assert!(r.add("C", &dir.path().join("c.oblik")).is_err());
        assert!(r.remove("A").is_err());
        assert_eq!(r.entries(), before);
        assert_eq!(Registry::load(list).unwrap().entries(), before);
    }
}
