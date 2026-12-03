//! Аналог списку баз у вікні запуску: назва + шлях до файлу.
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Файл-позначка портативної версії поряд із програмою.
const PORTABLE_MARK: &str = "oblik.portable";

/// Де лежить список баз: у портативній версії поряд із програмою,
/// інакше в теці налаштувань користувача.
pub fn registry_file(program_dir: Option<&Path>, config_dir: &Path) -> PathBuf {
    program_dir
        .filter(|dir| dir.join(PORTABLE_MARK).is_file())
        .unwrap_or(config_dir)
        .join("bases.json")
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
        if self.entries.iter().any(|e| e.path == path) {
            return Err(Error("Цей файл бази вже є у списку.".into()));
        }
        self.entries.push(Entry {
            name,
            path: path.to_path_buf(),
        });
        self.save()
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
        for e in self.entries.iter_mut().filter(|e| e.name == old) {
            e.name = new.clone();
        }
        self.save()
    }

    /// Лише прибирає зі списку. Файл бази залишається на диску.
    pub fn remove(&mut self, name: &str) -> Result<()> {
        self.get(name)?;
        self.entries.retain(|e| e.name != name);
        self.save()
    }

    /// Запис через тимчасовий файл, щоб збій не зіпсував список.
    fn save(&self) -> Result<()> {
        if let Some(dir) = self.file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = self.file.with_extension("tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(&self.entries)?)?;
        std::fs::rename(&tmp, &self.file)?;
        Ok(())
    }
}
