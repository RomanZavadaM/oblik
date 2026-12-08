//! Список інформаційних баз та файли баз. Не залежить від інтерфейсу.
mod base;
mod registry;

pub use base::{backup, create, open, verify, objects, ACCOUNTS};
pub use registry::{portable_dir, Entry, Registry};
pub use rusqlite;

#[derive(Debug)]
pub struct Error(pub String);
pub type Result<T> = std::result::Result<T, Error>;

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for Error {}
impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error(format!("Помилка файлу: {e}"))
    }
}
impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        Error(format!("Помилка бази: {e}"))
    }
}
impl From<serde_json::Error> for Error {
    fn from(e: serde_json::Error) -> Self {
        Error(format!("Пошкоджений список баз: {e}"))
    }
}
