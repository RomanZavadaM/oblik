use super::*;
use crate::cd::{OBJECT, SIGNATURE};

const PAGE: usize = 4096;

fn object(pages: &mut Vec<[u8; PAGE]>, data: &[u8], head: Option<usize>) -> u32 {
    let mut add = || {
        pages.push([0; PAGE]);
        pages.len() - 1
    };
    let head = head.unwrap_or_else(&mut add);
    let slots = add();
    let data_pages: Vec<usize> = data.chunks(PAGE).map(|_| add()).collect();
    for (i, (chunk, p)) in data.chunks(PAGE).zip(&data_pages).enumerate() {
        pages[*p][..chunk.len()].copy_from_slice(chunk);
        pages[slots][4 + 4 * i..8 + 4 * i].copy_from_slice(&(*p as u32).to_le_bytes());
    }
    pages[slots][..4].copy_from_slice(&(data_pages.len() as u32).to_le_bytes());
    pages[head][..8].copy_from_slice(OBJECT);
    pages[head][8..12].copy_from_slice(&(data.len() as u32).to_le_bytes());
    pages[head][24..28].copy_from_slice(&(slots as u32).to_le_bytes());
    head as u32
}

fn text(number: &str, width: usize) -> Vec<u8> {
    format!("{number:<width$}")
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect()
}

const DATE: [u8; 7] = [0x20, 0x26, 0x06, 0x28, 0x12, 0, 0];

/// Вигаданий файл: документ, його таблична частина та журнал.
fn file() -> (tempfile::TempDir, std::path::PathBuf) {
    company_file(0)
}

pub(in crate::cd) fn company_file(marked: u8) -> (tempfile::TempDir, std::path::PathBuf) {
    let mut pages = vec![[0; PAGE]; 3];
    pages[0][..8].copy_from_slice(SIGNATURE);
    pages[0][8..12].copy_from_slice(&[8, 2, 14, 0]);
    let mut table = |name: &str, fields: &str, row: Vec<u8>| {
        let mut data = vec![1; row.len()];
        data.extend(row);
        let data = object(&mut pages, &data, None);
        let described =
            format!("{{\"{name}\",0,{{\"Fields\",{fields}}},{{\"Files\",{data},0,0}}}}");
        object(&mut pages, described.as_bytes(), None)
    };
    let mut document = vec![0];
    document.extend([7; 16]);
    document.extend(DATE);
    document.extend(text("тр00-000001", 11));
    document.push(1);
    let mut part = vec![0];
    part.extend([7; 16]);
    part.extend([5; 4]);
    let mut journal = vec![0];
    journal.extend([7; 16]);
    journal.extend(DATE);
    journal.extend(11u16.to_le_bytes());
    journal.extend(text("тр00-000001", 11));
    journal.push(1);
    let mut company = vec![0];
    company.extend(9u8..=16);
    company.extend((1u8..=8).rev());
    company.push(marked);
    let tables = [
        table(
            "_DOCUMENT1",
            r#"{"_IDRREF","B",0,16,0,"CS"},{"_DATE_TIME","DT",0,0,0,"CS"},{"_NUMBER","NC",0,11,0,"CI"},{"_POSTED","L",0,0,0,"CS"}"#,
            document,
        ),
        table(
            "_DOCUMENT1_VT2",
            r#"{"_DOCUMENT1_IDRREF","B",0,16,0,"CS"},{"_KEYFIELD","B",0,4,0,"CS"}"#,
            part,
        ),
        table(
            "_DOCUMENTJOURNAL3",
            r#"{"_DOCUMENTRREF","B",0,16,0,"CS"},{"_DATE_TIME","DT",0,0,0,"CS"},{"_NUMBER","NVC",0,11,0,"CI"},{"_POSTED","L",0,0,0,"CS"}"#,
            journal,
        ),
        table(
            "_REFERENCE42",
            r#"{"_IDRREF","B",0,16,0,"CS"},{"_MARKED","L",0,0,0,"CS"}"#,
            company,
        ),
    ];
    let mut root = vec![0; 32];
    root.extend((tables.len() as u32).to_le_bytes());
    for t in tables {
        root.extend(t.to_le_bytes());
    }
    object(&mut pages, &root, Some(2));
    let count = pages.len() as u32;
    pages[0][12..16].copy_from_slice(&count.to_le_bytes());
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("copy.1CD");
    std::fs::write(&path, pages.concat()).unwrap();
    (dir, path)
}

#[test]
fn copies_the_document_with_its_part_and_journal() {
    let (_dir, path) = file();
    let mut db = Database::open_rw(&path).unwrap();
    let new = NewDocument {
        id: [9; 16],
        number: "тр00-000002".into(),
        date: DATE,
    };
    let rows = db.clone_document("_DOCUMENT1", &[7; 16], &new).unwrap();
    assert_eq!(rows.len(), 3);
    let tables = db.tables().unwrap();
    let document = db.matching(&tables[0], "_IDRREF", &[9; 16]).unwrap();
    assert_eq!(number_text(&tables[0], &document[0]), "тр00-000002");
    assert_eq!(value(&tables[0], &document[0], "_POSTED"), Some(&[0u8][..]));
    let part = db
        .matching(&tables[1], "_DOCUMENT1_IDRREF", &[9; 16])
        .unwrap();
    assert_eq!(
        value(&tables[1], &part[0], "_KEYFIELD"),
        Some(&[5u8; 4][..])
    );
    let journal = db.matching(&tables[2], "_DOCUMENTRREF", &[9; 16]).unwrap();
    assert_eq!(value(&tables[2], &journal[0], "_POSTED"), Some(&[0u8][..]));
}

#[test]
fn a_taken_number_changes_nothing() {
    let (_dir, path) = file();
    let before = std::fs::read(&path).unwrap();
    let mut db = Database::open_rw(&path).unwrap();
    let new = NewDocument {
        id: [9; 16],
        number: "тр00-000001".into(),
        date: DATE,
    };
    assert!(db.clone_document("_DOCUMENT1", &[7; 16], &new).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), before);
}
