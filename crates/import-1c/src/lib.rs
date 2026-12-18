//! Імпорт з 1С: вивантаження `.dt` або файлова база `.1CD`. Тільки читає, джерело не змінює.
pub mod cd;
mod config;
mod doc_kind;
mod events;
mod import;
mod rows;
mod schema;
pub mod tokens;

pub use doc_kind::{doc_kinds, DocField, DocFieldKind, DocKind, DocPart};
pub use import::{import, Progress, Summary};

use flate2::bufread::DeflateDecoder;
use std::fs::File;
use std::io::{self, BufReader, Read};
use std::path::Path;

const HEADER: &[u8; 9] = b"1CIBDmpF3";

/// Відкриває `.dt` і повертає потік розпакованих даних (файл у пам'ять не читається).
pub fn open(path: &Path) -> io::Result<BufReader<impl Read>> {
    let mut file = BufReader::new(File::open(path)?);
    let mut header = [0; 9];
    file.read_exact(&mut header)?;
    if &header != HEADER {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Це не вивантаження .dt відомого формату",
        ));
    }
    Ok(BufReader::with_capacity(1 << 20, DeflateDecoder::new(file)))
}
