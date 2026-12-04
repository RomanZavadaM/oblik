//! Наскрізна перевірка імпорту на вигаданому вивантаженні, складеному тут же.
use super::*;
use flate2::{write::DeflateEncoder, Compression};
use std::io::Write;

/// Записувач формату `.dt` для тестів.
#[derive(Default)]
struct Dump {
    out: Vec<u8>,
    /// Скільки списків треба закрити перед наступним токеном.
    closing: usize,
    opening: bool,
}

impl Dump {
    fn token(&mut self, kind: u8, payload: &[u8]) {
        while self.closing > usize::from(!self.opening) {
            self.out.push(0x20);
            self.closing -= 1;
        }
        let mut first = kind;
        if self.closing == 1 {
            first |= 0x20;
            self.closing = 0;
        }
        if self.opening {
            first |= 0x40;
            self.opening = false;
        }
        self.out.push(first);
        self.out.extend(payload);
    }
    fn open(&mut self) -> &mut Self {
        if self.opening {
            self.token(0, &[]);
        }
        self.opening = true;
        self
    }
    fn close(&mut self) -> &mut Self {
        if self.opening {
            self.token(0, &[]);
        }
        self.closing += 1;
        self
    }
    fn int(&mut self, v: i64) -> &mut Self {
        match v {
            0..=9 => self.token(v as u8 + 1, &[]),
            -255..=-1 => self.token(0x0c, &[(-v) as u8]),
            _ => self.token(0x0f, &(v as u32).to_le_bytes()),
        }
        self
    }
    fn bytes(&mut self, v: &[u8]) -> &mut Self {
        self.token(0x1a, &[&[v.len() as u8], v].concat());
        self
    }
    fn text(&mut self, v: &str) -> &mut Self {
        let units: Vec<u8> = v.encode_utf16().flat_map(u16::to_le_bytes).collect();
        self.token(
            0x17,
            &[&[(units.len() / 2) as u8], units.as_slice()].concat(),
        );
        self
    }
    fn number(&mut self, v: &str) -> &mut Self {
        self.token(0x16, &[]);
        self.bytes(v.as_bytes())
    }
    fn uuid(&mut self, n: u8) -> &mut Self {
        self.token(0x15, &[n; 16]);
        self
    }
    fn date(&mut self, days: u64) -> &mut Self {
        self.token(0x11, &(days * 86_400 * 10_000).to_le_bytes());
        self
    }
    /// Колонка рядка таблиці: ознака 1 і значення.
    fn col(&mut self) -> &mut Self {
        self.int(1)
    }

    fn field(&mut self, name: &str, code: u8, precision: i64, target: &str) {
        // кирилиця в один байт не вміщається, тому пишеться як UTF-16
        if name.is_ascii() {
            self.open().bytes(name.as_bytes()).int(0);
        } else {
            self.open().text(name).int(0);
        }
        self.open()
            .int(1)
            .open()
            .int(i64::from(code))
            .int(0)
            .int(precision);
        if target.is_empty() {
            self.int(0);
        } else {
            self.bytes(target.as_bytes());
        }
        self.int(3).close().close().close();
    }

    fn table(&mut self, name: &str, fields: &[(&str, u8, i64, &str)]) {
        self.open().bytes(name.as_bytes()).int(78).int(1).int(0);
        self.open().int(fields.len() as i64);
        for (n, code, precision, target) in fields {
            self.field(n, *code, *precision, target);
        }
        self.close();
        self.open().int(0).close(); // табличних частин немає
        self.close();
    }

    fn file(&self, path: &Path) {
        let mut out = b"1CIBDmpF3".to_vec();
        let mut z = DeflateEncoder::new(&mut out, Compression::fast());
        z.write_all(&self.out).unwrap();
        z.write_all(&vec![0x20; self.closing]).unwrap();
        z.finish().unwrap();
        std::fs::write(path, out).unwrap();
    }
}

fn sample() -> Dump {
    let mut d = Dump::default();
    d.open().text("Database").open().int(0);
    // опис таблиць
    d.open().int(0).open().int(2);
    d.table(
        "Acc1",
        &[
            ("ID", b'R', 0, "Acc1"),
            ("Code", b'S', 0, ""),
            ("Description", b'S', 0, ""),
        ],
    );
    d.table(
        "AccRg2",
        &[
            ("Period", b'T', 0, ""),
            ("LineNo", b'N', 0, ""),
            ("Active", b'L', 0, ""),
            ("AccountDt", b'R', 0, "Acc1"),
            ("AccountCt", b'R', 0, "Acc1"),
            ("Сумма", b'N', 2, ""),
        ],
    );
    d.close().close();
    // дані: рахунки
    d.open().int(0);
    for (id, code) in [(1u8, "301"), (2, "70")] {
        d.open().col().uuid(id).col().bytes(code.as_bytes()).col();
        d.text("Рахунок").close();
    }
    d.close();
    // дані: проводки (дробова, від'ємна ціла)
    d.open().int(0);
    d.open().col().date(739_251).col().int(1).col().int(1);
    d.col().uuid(1).col().uuid(2).col().number("1250.5").close();
    d.open().col().date(739_251).col().int(2).col().int(1);
    d.col().uuid(1).col().uuid(2).col().int(-100).close();
    d.close();
    d.close().close();
    d
}

#[test]
fn accounts_and_entries_arrive_in_a_new_base() {
    let dir = tempfile::tempdir().unwrap();
    let (source, target) = (dir.path().join("a.dt"), dir.path().join("a.oblik"));
    sample().file(&source);
    let summary = import(&source, &target, &mut |_| {}).unwrap();
    assert_eq!((summary.accounts, summary.entries, summary.rows), (2, 2, 4));
    let c = oblik_storage::open(&target).unwrap();
    let (sum, code): (i64, String) = c
        .query_row(
            "SELECT sum(e.amount), min(a.code) FROM entry e JOIN account a ON a.id = e.dt",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!((sum, code.as_str()), (125_050 - 10_000, "301"));
    // наявну базу не перезаписує
    assert!(import(&source, &target, &mut |_| {}).is_err());
}

#[test]
fn broken_dump_leaves_no_base() {
    let dir = tempfile::tempdir().unwrap();
    let (source, target) = (dir.path().join("a.dt"), dir.path().join("a.oblik"));
    let mut d = sample();
    d.out.truncate(d.out.len() / 2);
    d.closing = 0;
    d.file(&source);
    assert!(import(&source, &target, &mut |_| {}).is_err());
    assert!(!target.exists());
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    std::fs::write(&source, "не вивантаження").unwrap();
    assert!(import(&source, &target, &mut |_| {}).is_err());
}
