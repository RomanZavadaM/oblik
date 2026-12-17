use super::*;
use flate2::{write::DeflateEncoder, Compression};
use oblik_storage::rusqlite::Connection;
use std::io::Write;

/// Складає файл `.1CD` з вигаданими даними.
struct File1c {
    pages: Vec<[u8; PAGE]>,
}

impl File1c {
    fn page(&mut self) -> usize {
        self.pages.push([0; PAGE]);
        self.pages.len() - 1
    }

    fn put(&mut self, page: usize, at: usize, data: &[u8]) {
        self.pages[page][at..at + data.len()].copy_from_slice(data);
    }

    /// Об'єкт у сторінці `head` (або новій) з одним листком розміщення.
    fn object(&mut self, data: &[u8], head: Option<usize>) -> u32 {
        let head = head.unwrap_or_else(|| self.page());
        let table = self.page();
        let mut count = 0u32;
        for chunk in data.chunks(PAGE) {
            let p = self.page();
            self.put(p, 0, chunk);
            self.put(table, 4 + count as usize * 4, &(p as u32).to_le_bytes());
            count += 1;
        }
        self.put(table, 0, &count.to_le_bytes());
        self.put(head, 0, OBJECT);
        self.put(head, 8, &(data.len() as u32).to_le_bytes());
        self.put(head, 24, &(table as u32).to_le_bytes());
        head as u32
    }
}

fn utf16le(text: &str) -> Vec<u8> {
    text.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

fn nvc(text: &str, length: usize) -> Vec<u8> {
    let data = utf16le(text);
    let mut out = ((data.len() / 2) as u16).to_le_bytes().to_vec();
    out.extend(data);
    out.resize(2 + length * 2, 0);
    out
}

fn packed(value: i64, digits: usize) -> Vec<u8> {
    let text = format!("{}{:0digits$}", i32::from(value >= 0), value.unsigned_abs());
    let mut out = vec![0; (digits + 2) / 2];
    for (i, c) in text.bytes().enumerate() {
        out[i / 2] |= (c - b'0') << if i.is_multiple_of(2) { 4 } else { 0 };
    }
    out
}

fn stamp(text: &str) -> Vec<u8> {
    text.as_bytes()
        .chunks(2)
        .map(|p| (p[0] - b'0') * 16 + p[1] - b'0')
        .collect()
}

fn deflate(text: &str) -> Vec<u8> {
    let mut e = DeflateEncoder::new(Vec::new(), Compression::default());
    e.write_all(text.as_bytes()).unwrap();
    e.finish().unwrap()
}

/// (назва, поля як в описі, записи без ознаки вилучення)
type Sample = (&'static str, Vec<&'static str>, Vec<Vec<u8>>);

fn build(tables: Vec<Sample>, blob: &[u8]) -> Vec<u8> {
    let mut f = File1c {
        pages: vec![[0; PAGE]; 3],
    };
    f.put(0, 0, SIGNATURE);
    f.put(0, 8, &[8, 2, 14, 0]);
    let blob = f.object(blob, None);
    let mut root = vec![0; 32];
    root.extend((tables.len() as u32).to_le_bytes());
    for (name, fields, records) in tables {
        // нульовий запис зарезервований і позначений вилученим
        let size = records.first().map_or(4, Vec::len) + 1;
        let mut data = vec![1; size.max(5)];
        for r in records {
            data.push(0);
            data.extend(r);
        }
        let data = f.object(&data, None);
        // «#індекс:ПОЛЕ» у переліку полів додає поле до індексу таблиці
        let (indexed, fields): (Vec<_>, Vec<_>) =
            fields.into_iter().partition(|f| f.starts_with("#індекс:"));
        let indexes = indexed
            .iter()
            .map(|f| format!("{{\"{}\",16}}", &f["#індекс:".len()..]))
            .collect::<Vec<_>>()
            .join(",\n");
        let text = format!(
            "{{\"{name}\",0,\n{{\"Fields\",\n{}\n}},\n{{\"Indexes\",\n{{\"IDX\",1,\n{indexes}\n}}\n}},\n{{\"Files\",{data},{blob},0}}\n}}",
            fields.join(",\n")
        );
        root.extend(f.object(text.as_bytes(), None).to_le_bytes());
    }
    f.object(&root, Some(2));
    let count = f.pages.len() as u32;
    f.put(0, 12, &count.to_le_bytes());
    f.pages.concat()
}

/// Посилання так, як воно лежить у файлі.
fn id(n: u8) -> Vec<u8> {
    vec![n; 16]
}

fn accounting_sample() -> Vec<u8> {
    // блок 0 зарезервований; кожне значення тут вміщується в один блок
    let mut blob = vec![0; 256];
    let mut store = |data: Vec<u8>| {
        let block = (blob.len() / 256) as u32;
        let mut chunk = vec![0; 4];
        chunk.extend((data.len() as u16).to_le_bytes());
        chunk.extend(&data);
        chunk.resize(256, 0);
        blob.extend(chunk);
        let mut value = block.to_le_bytes().to_vec();
        value.extend((data.len() as u32).to_le_bytes());
        value
    };
    let field = "11111111-1111-1111-1111-111111111111";
    let object = "22222222-2222-2222-2222-222222222222";
    let described = store(deflate(&format!(
        "{{1,{{3,{{1,0,{field}}},\"Сумма\",{{1,\"uk\",\"Сума\"}},\"\"}}}}"
    )));
    let numbers = store(deflate(&format!("{{x,{{1,{{{field},\"Fld\",5}}}}}}")));
    let storage = vec![
        r#"{"FILENAME","NVC",0,40,0,"CI"}"#,
        r#"{"BINARYDATA","I",0,0,0,"CS"}"#,
        r#"{"PARTNO","N",0,10,0,"CS"}"#,
    ];
    let file = |name: &str, data: &[u8]| [nvc(name, 40), data.to_vec(), packed(0, 10)].concat();

    let account = |n: u8, code: &str| [id(n), nvc(code, 5), nvc("Назва", 10), vec![0]].concat();
    let entry = [
        stamp("20240305101500"),
        id(9),
        packed(1, 9),
        vec![1],
        id(1),
        id(2),
        packed(-12345, 15),
    ]
    .concat();
    build(
        vec![
            ("CONFIG", storage.clone(), vec![file(object, &described)]),
            ("PARAMS", storage, vec![file("DBNames", &numbers)]),
            (
                "_ACC1",
                vec![
                    r#"{"_IDRREF","B",0,16,0,"CS"}"#,
                    r#"{"_CODE","NVC",0,5,0,"CS"}"#,
                    r#"{"_DESCRIPTION","NVC",0,10,0,"CS"}"#,
                    r#"{"_OFFBALANCE","L",0,0,0,"CS"}"#,
                ],
                vec![account(1, "311"), account(2, "361")],
            ),
            (
                "_ACCRG2",
                vec![
                    r#"{"_PERIOD","DT",0,0,0,"CS"}"#,
                    r#"{"_RECORDERRREF","B",0,16,0,"CS"}"#,
                    r#"{"_LINENO","N",0,9,0,"CS"}"#,
                    r#"{"_ACTIVE","L",0,0,0,"CS"}"#,
                    r#"{"_ACCOUNTDTRREF","B",0,16,0,"CS"}"#,
                    r#"{"_ACCOUNTCTRREF","B",0,16,0,"CS"}"#,
                    r#"{"_FLD5","N",0,15,2,"CS"}"#,
                ],
                vec![entry],
            ),
        ],
        &blob,
    )
}

#[test]
fn imports_a_file_base() {
    let bytes = accounting_sample();
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("1Cv8.1CD");
    std::fs::write(&source, bytes).unwrap();
    let target = dir.path().join("base.oblik");
    let summary = crate::import(&source, &target, &mut |_| {}).unwrap();
    assert_eq!((summary.accounts, summary.entries), (2, 1));

    let c = Connection::open(&target).unwrap();
    let row: (String, String, i64, i64) = c
        .query_row(
            "SELECT e.period, a.code, e.amount, e.line
             FROM entry e JOIN account a ON a.id = e.dt",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .unwrap();
    assert_eq!(row, ("2024-03-05 10:15:00".into(), "311".into(), -12345, 1));
}

#[test]
fn references_match_the_dump_order() {
    let stored: Vec<u8> = (1..=16).collect();
    assert_eq!(
        reference(&stored),
        Cell::Ref([16, 15, 14, 13, 12, 11, 10, 9, 1, 2, 3, 4, 5, 6, 7, 8])
    );
    assert_eq!(reference(&[0; 16]), Cell::Empty);
}

#[test]
fn names_match_the_dump() {
    assert_eq!(logical_table("_DOCUMENT34").as_deref(), Some("Document34"));
    assert_eq!(
        logical_table("_DOCUMENT34_VT567").as_deref(),
        Some("Document34.VT567")
    );
    assert_eq!(
        logical_table("_ACC12_EXTDIM3").as_deref(),
        Some("Acc12.ExtDim3")
    );
    assert_eq!(logical_table("_ACCRGED7").as_deref(), Some("AccRgED7"));
    assert_eq!(logical_table("_ACCRGCT7"), None);
    assert_eq!(logical_table("_DOCUMENTCHNGR9"), None);
    assert_eq!(logical_table("CONFIG"), None);
    let name = |f: &str| logical(f).map(|(n, _)| n);
    assert_eq!(name("_FLD12RREF").as_deref(), Some("Fld12"));
    assert_eq!(name("_FLD12DT").as_deref(), Some("Fld12Dt"));
    assert_eq!(name("_FLD12CTRREF").as_deref(), Some("Fld12Ct"));
    assert_eq!(name("_FLD12_RRREF").as_deref(), Some("Fld12"));
    assert_eq!(name("_IDRREF").as_deref(), Some("ID"));
    assert_eq!(name("_DATE_TIME").as_deref(), Some("Date_Time"));
    assert_eq!(name("_ACCOUNTDTRREF").as_deref(), Some("AccountDt"));
    assert_eq!(name("_RECORDERRREF").as_deref(), Some("Recorder"));
    assert_eq!(name("_LINENO45").as_deref(), Some("LineNo45"));
    assert_eq!(name("_KEYFIELD"), None);
}

#[test]
fn packed_values() {
    // знак 1 — додатне; 12345,67
    assert_eq!(number(&[0x11, 0x23, 0x45, 0x67], 7), Some(1_234_567));
    assert_eq!(number(&[0x00, 0x50], 2), Some(-5));
    assert_eq!(
        date(&[0x20, 0x24, 0x03, 0x09, 0x23, 0x05, 0x59]).as_deref(),
        Some("2024-03-09 23:05:59")
    );
    assert_eq!(date(&[0, 1, 1, 1, 0, 0, 0]), None);
    assert_eq!(plain(-495_210, 2), "-4952.1");
    assert_eq!(plain(1200, 2), "12");
}

#[test]
fn patches_one_field_and_nothing_else() {
    let rows: Vec<Vec<u8>> = (1..=3)
        .map(|n| [id(n), nvc(&format!("Назва {n}"), 10), vec![0]].concat())
        .collect();
    let bytes = build(
        vec![(
            "_REF9",
            vec![
                r#"{"_IDRREF","B",0,16,0,"CS"}"#,
                r#"{"_DESCRIPTION","NVC",0,10,0,"CS"}"#,
                r#"{"_MARKED","L",0,0,0,"CS"}"#,
                "#індекс:_IDRREF",
            ],
            rows,
        )],
        &[0; 256],
    );
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("copy.1CD");
    std::fs::write(&path, &bytes).unwrap();

    // читання не дозволяє писати
    let mut db = Database::open(&path).unwrap();
    let table = db.tables().unwrap().remove(0);
    assert!(db
        .patch(&table, ("_IDRREF", &id(2)), ("_DESCRIPTION", "Нова"))
        .is_err());

    let mut db = Database::open_rw(&path).unwrap();
    // поле з індексу чіпати не можна
    assert!(db
        .patch(&table, ("_DESCRIPTION", &nvc("x", 10)), ("_IDRREF", "x"))
        .is_err());
    assert!(db
        .patch(&table, ("_IDRREF", &id(2)), ("_DESCRIPTION", "Нова"))
        .unwrap());
    assert!(!db
        .patch(&table, ("_IDRREF", &id(9)), ("_DESCRIPTION", "Нова"))
        .unwrap());
    // занадто довгий текст відхиляється й нічого не псує
    assert!(db
        .patch(
            &table,
            ("_IDRREF", &id(2)),
            ("_DESCRIPTION", "дуже довга назва")
        )
        .is_err());

    let after = std::fs::read(&path).unwrap();
    assert_eq!(after.len(), bytes.len());
    let changed: Vec<usize> = (0..after.len()).filter(|&i| after[i] != bytes[i]).collect();
    // змінилися лише байти поля «Назва» другого запису
    let (first, last) = (changed[0], *changed.last().unwrap());
    assert!(last - first < 2 + 10 * 2, "{first}..{last}");

    let mut db = Database::open(&path).unwrap();
    let table = db.tables().unwrap().remove(0);
    let mut names = Vec::new();
    db.records(&table, &mut |_, r, _| {
        let f = &table.fields[1];
        let data = raw(f, r).unwrap();
        let n = usize::from(u16::from_le_bytes([data[0], data[1]]));
        names.push(String::from_utf16_lossy(
            &data[2..2 + n * 2]
                .chunks(2)
                .map(|p| u16::from_le_bytes([p[0], p[1]]))
                .collect::<Vec<_>>(),
        ));
        Ok(())
    })
    .unwrap();
    assert_eq!(names, ["Назва 1", "Нова", "Назва 3"]);
    // хвіст поля — пробіли, як у файлах 1С
    let after = std::fs::read(&path).unwrap();
    let at = after
        .windows(utf16le("Нова").len())
        .position(|w| w == utf16le("Нова"))
        .unwrap();
    let tail = &after[at + utf16le("Нова").len()..][..4];
    assert_eq!(tail, [0x20, 0, 0x20, 0]);
}

#[test]
fn packed_numbers_round_trip_through_the_patch() {
    let rows: Vec<Vec<u8>> = (1..=2)
        .map(|n| [id(n), packed(1000 * i64::from(n), 15), vec![0]].concat())
        .collect();
    let bytes = build(
        vec![(
            "_ACCRG9",
            vec![
                r#"{"_IDRREF","B",0,16,0,"CS"}"#,
                r#"{"_FLD1","N",0,15,2,"CS"}"#,
                r#"{"_MARKED","L",0,0,0,"CS"}"#,
                "#індекс:_IDRREF",
            ],
            rows,
        )],
        &[0; 256],
    );
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("copy.1CD");
    std::fs::write(&path, &bytes).unwrap();
    let mut db = Database::open_rw(&path).unwrap();
    let table = db.tables().unwrap().remove(0);
    assert!(db
        .patch_number(&table, ("_IDRREF", &id(2)), ("_FLD1", -12345))
        .unwrap());
    assert!(db
        .patch_number(&table, ("_IDRREF", &id(2)), ("_FLD1", 10_i64.pow(15)))
        .is_err());
    assert!(db
        .patch_number(&table, ("_IDRREF", &id(1)), ("_IDRREF", 1))
        .is_err());
    // складений ключ: пише лише коли запис один
    let (one, two) = (id(1), id(2));
    let marked: &[u8] = &[0];
    let all = [("_MARKED", Some(marked))];
    assert_eq!(
        db.patch_number_unique(&table, &all, ("_FLD1", 7)).unwrap(),
        2
    );
    let missing = [("_IDRREF", Some(&one[..])), ("_MARKED", None)];
    assert_eq!(
        db.patch_number_unique(&table, &missing, ("_FLD1", 7))
            .unwrap(),
        0
    );
    let exact = [("_IDRREF", Some(&two[..])), ("_MARKED", Some(marked))];
    assert_eq!(
        db.patch_number_unique(&table, &exact, ("_FLD1", -12345))
            .unwrap(),
        1
    );
    let mut db = Database::open(&path).unwrap();
    let mut values = Vec::new();
    db.records(&table, &mut |_, r, _| {
        values.push(number(raw(&table.fields[1], r).unwrap(), 15).unwrap());
        Ok(())
    })
    .unwrap();
    assert_eq!(values, [1000, -12345]);
    // байти нового числа збігаються з тим, як їх складає 1С
    let expected = packed(-12345, 15);
    let at = std::fs::read(&path)
        .unwrap()
        .windows(expected.len())
        .position(|w| w == expected)
        .unwrap();
    assert!(at > 0);
}

#[test]
fn sequential_account_edits_show_where_snapshots_diverge() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("sample.1CD");
    let local = dir.path().join("initial.oblik");
    let original = accounting_sample();
    std::fs::write(&source, &original).unwrap();
    let title = |path: &std::path::Path| -> String {
        let db = oblik_storage::open(path).unwrap();
        let sql = "SELECT title FROM account WHERE code = '311'";
        db.query_row(sql, [], |row| row.get(0)).unwrap()
    };
    crate::import(&source, &local, &mut |_| {}).unwrap();
    assert_eq!(title(&local), "Назва");

    // Контрольна зміна лише в SQLite. Це межа сховищ, не команда інтерфейсу.
    let db = oblik_storage::open(&local).unwrap();
    let sql = "UPDATE account SET title = ?1 WHERE code = '311'";
    assert_eq!(db.execute(sql, ["Зміна"]).unwrap(), 1);
    drop(db);
    let saved = title(&local);
    assert_eq!(saved, "Зміна");
    assert_eq!(std::fs::read(&source).unwrap(), original);

    // Окремо перевіряємо низькорівневий запис у штучну 1CD і наступну
    // сторонню зміну. Жоден із цих кроків не запускає платформу 1С.
    for (name, value) in [("first.oblik", saved.as_str()), ("next.oblik", "Інша")] {
        let mut file = Database::open_rw(&source).unwrap();
        #[cfg(windows)]
        assert!(Database::open_rw(&source).is_err());
        let accounts = file
            .tables()
            .unwrap()
            .into_iter()
            .find(|t| t.name == "_ACC1")
            .unwrap();
        let key = id(1);
        let updated = file
            .patch(&accounts, ("_IDRREF", &key), ("_DESCRIPTION", value))
            .unwrap();
        assert!(updated);
        file.file.sync_all().unwrap();
        drop(file);

        let fresh = dir.path().join(name);
        let summary = crate::import(&source, &fresh, &mut |_| {}).unwrap();
        assert_eq!((summary.accounts, summary.entries), (2, 1));
        assert_eq!(title(&fresh), value);
        let check = oblik_storage::open(&fresh).unwrap();
        let query = "SELECT e.amount, a.title FROM entry e JOIN account a ON a.id = e.ct";
        let row: (i64, String) = check
            .query_row(query, [], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap();
        assert_eq!(row, (-12345, "Назва".into()));
    }
    // Попередній знімок не можна вважати актуальним після зовнішньої зміни.
    assert_eq!(title(&local), "Зміна");
    assert_eq!(title(&dir.path().join("next.oblik")), "Інша");
}

#[test]
fn reject_stale_company_before_writing() {
    let (_dir, path) = super::clone::tests::company_file(0);
    let (_other, changed) = super::clone::tests::company_file(1);
    let original = std::fs::read(&path).unwrap();
    let newer = std::fs::read(&changed).unwrap();
    assert_eq!(original.len(), newer.len());
    // Одна позначка, той самий ідентифікатор підприємства.
    let differences = original.iter().zip(&newer).filter(|(a, b)| a != b);
    assert_eq!(differences.count(), 1);
    let (reader, version) = Database::open_snapshot(&path).unwrap();
    drop(reader);
    assert!(Database::open_current(&path, None).is_err());
    assert!(Database::open_current(&changed, Some(version)).is_err());
    assert_eq!(std::fs::read(&changed).unwrap(), newer);
    std::fs::write(&path, &newer).unwrap();
    assert!(Database::open_current(&path, Some(version)).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), newer);
    let (reader, fresh) = Database::open_snapshot(&path).unwrap();
    drop(reader);
    assert_ne!(fresh, version);
    let db = Database::open_current(&path, Some(fresh)).unwrap();
    assert!(db.writable);
    drop(db);
    assert_eq!(std::fs::read(&path).unwrap(), newer);
}

#[test]
fn guarded_session_excludes_other_process() {
    const PROBE: &str = "OBLIK_TEST_CD_SESSION_PATH";
    if let Some(path) = std::env::var_os(PROBE) {
        let path = std::path::Path::new(&path);
        assert!(Database::open_snapshot(path).is_err());
        assert!(Database::session(path, true).is_err());
        println!("session-busy");
        return;
    }
    let (_dir, path) = super::clone::tests::company_file(0);
    let probe = || {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["guarded_session_excludes_other_process", "--nocapture"])
            .env(PROBE, &path)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        let report = String::from_utf8_lossy(&output.stdout);
        assert!(report.contains("session-busy"));
    };
    let (reader, version) = Database::open_snapshot(&path).unwrap();
    probe();
    drop(reader);
    let writer = Database::open_current(&path, Some(version)).unwrap();
    probe();
    drop(writer);
    assert!(Database::open_snapshot(&path).is_ok());
}

#[test]
fn imported_revision_survives_reopen_and_rejects_changes_before_backup() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("sample.1CD");
    let local = dir.path().join("test.oblik");
    std::fs::write(&source, accounting_sample()).unwrap();
    crate::import(&source, &local, &mut |_| {}).unwrap();
    let db = oblik_storage::open(&local).unwrap();
    let initial = Revision::load(&db).unwrap().unwrap();
    let insert = "INSERT INTO own_doc VALUES (randomblob(16), 'sample', '{}', '1')";
    db.execute(insert, []).unwrap();
    drop(db);

    // Закриваємо обидва файли. В іншому сеансі змінюємо одне поле.
    let mut other = Database::open_current(&source, Some(initial)).unwrap();
    let table = other
        .tables()
        .unwrap()
        .into_iter()
        .find(|t| t.name == "_ACC1")
        .unwrap();
    let key = ("_IDRREF", id(1));
    let field = ("_DESCRIPTION", "Інша");
    assert!(other.patch(&table, (key.0, &key.1), field).unwrap());
    drop(other);
    let changed = std::fs::read(&source).unwrap();
    for undo in [false, true] {
        let error = apply(&source, &local, undo).unwrap_err();
        assert!(error.to_string().contains("База змінилася"));
        assert_eq!(std::fs::read(&source).unwrap(), changed);
    }
    let db = oblik_storage::open(&local).unwrap();
    assert_eq!(Revision::load(&db).unwrap(), Some(initial));
    let delete = "DELETE FROM settings WHERE key = 'source.1cd.sha256'";
    db.execute(delete, []).unwrap();
    drop(db);
    let error = apply(&source, &local, false).unwrap_err();
    assert!(error.to_string().contains("Немає відбитка"));
    assert_eq!(std::fs::read(&source).unwrap(), changed);
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
}

#[test]
fn saved_revision_allows_next_session_only_on_updated_copy() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("copy.1CD");
    let local = dir.path().join("test.oblik");
    std::fs::write(&source, accounting_sample()).unwrap();
    crate::import(&source, &local, &mut |_| {}).unwrap();
    let db = oblik_storage::open(&local).unwrap();
    let initial = Revision::load(&db).unwrap();
    let mut file = Database::open_current(&source, initial).unwrap();
    let table = file
        .tables()
        .unwrap()
        .into_iter()
        .find(|t| t.name == "_ACC1")
        .unwrap();
    let key = id(1);
    let field = ("_DESCRIPTION", "Зміна");
    assert!(file.patch(&table, ("_IDRREF", &key), field).unwrap());
    file.file.sync_all().unwrap();
    file.revision().unwrap().save(&db).unwrap();
    drop(file);
    drop(db);
    let db = oblik_storage::open(&local).unwrap();
    let current = Revision::load(&db).unwrap();
    assert_ne!(initial, current);
    assert!(Database::open_current(&source, current).is_ok());
    assert!(Database::open_current(&source, initial).is_err());
}

/// Збій після запису в 1CD, до збереження відбитка: резерв лишається, повтор відхиляється,
/// свіжий відбиток сам не приймається.
#[test]
fn failed_revision_save_keeps_backup_and_blocks_retry() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("copy.1CD");
    let local = dir.path().join("test.oblik");
    std::fs::write(&source, accounting_sample()).unwrap();
    crate::import(&source, &local, &mut |_| {}).unwrap();
    let original = std::fs::read(&source).unwrap();
    let db = oblik_storage::open(&local).unwrap();
    let initial = Revision::load(&db).unwrap();
    db.execute_batch(
        "INSERT INTO own_doc VALUES (randomblob(16), 'sample', '{}', '1');
         CREATE TRIGGER fail_save BEFORE INSERT ON settings WHEN NEW.key = 'source.1cd.sha256'
         BEGIN SELECT RAISE(ABORT, 'збій фіксації'); END;",
    )
    .unwrap();
    drop(db);

    let error = apply(&source, &local, false).unwrap_err().to_string();
    assert!(error.contains("Запис перервано"), "{error}");
    assert!(error.contains("збій фіксації"), "{error}");
    let backups: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.to_string_lossy().contains(".before-oblik-"))
        .collect();
    assert_eq!(backups.len(), 1);
    assert!(error.contains(&backups[0].display().to_string()), "{error}");
    assert_eq!(std::fs::read(&backups[0]).unwrap(), original);
    let db = oblik_storage::open(&local).unwrap();
    assert_eq!(Revision::load(&db).unwrap(), initial);

    // Стан «у файл 1С записано, відбиток старий»: повтор не пише й не чіпає резерв.
    db.execute_batch("DROP TRIGGER fail_save").unwrap();
    drop(db);
    let mut file = Database::open_current(&source, initial).unwrap();
    let table = file
        .tables()
        .unwrap()
        .into_iter()
        .find(|t| t.name == "_ACC1")
        .unwrap();
    let key = id(1);
    let field = ("_DESCRIPTION", "Зміна");
    assert!(file.patch(&table, ("_IDRREF", &key), field).unwrap());
    drop(file);
    let written = std::fs::read(&source).unwrap();
    let error = apply(&source, &local, false).unwrap_err();
    assert!(error.to_string().contains("База змінилася"));
    assert_eq!(std::fs::read(&source).unwrap(), written);
    assert_eq!(std::fs::read(&backups[0]).unwrap(), original);
    let db = oblik_storage::open(&local).unwrap();
    assert_eq!(Revision::load(&db).unwrap(), initial);
}

#[test]
fn appended_texts_are_read_back_and_old_ones_stay() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("copy.1CD");
    std::fs::write(&path, accounting_sample()).unwrap();
    let mut db = Database::open_rw(&path).unwrap();
    let table = db
        .tables()
        .unwrap()
        .into_iter()
        .find(|t| t.name == "CONFIG")
        .unwrap();
    let before = db.object(table.blob).unwrap();
    let mut old = vec![0; before.length as usize];
    db.read(&before, 0, &mut old).unwrap();
    // короткий текст, кілька блоків і більше за сторінку
    let samples: Vec<Vec<u8>> = [14, 700, 3 * PAGE]
        .iter()
        .map(|n| (0..*n).map(|i| (i % 251) as u8).collect())
        .collect();
    let values: Vec<[u8; 8]> = samples
        .iter()
        .map(|data| db.append_blob(&table, data).unwrap())
        .collect();
    assert_eq!(db.append_blob(&table, &[]).unwrap(), [0; 8]);
    drop(db);
    let mut db = Database::open(&path).unwrap();
    let blob = db.object(table.blob).unwrap();
    for (value, data) in values.iter().zip(&samples) {
        assert_eq!(&db.blob(&blob, value).unwrap(), data);
    }
    let mut kept = vec![0; old.len()];
    db.read(&blob, 0, &mut kept).unwrap();
    assert_eq!(kept, old);
}

/// Запис вибраних: у звіті лише вибраний документ із власною причиною відмови;
/// порожній чи застарілий вибір відхиляється без резерву й без запису.
#[test]
fn selected_documents_report_only_the_choice_and_reject_stale_one() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("copy.1CD");
    let local = dir.path().join("test.oblik");
    std::fs::write(&source, accounting_sample()).unwrap();
    crate::import(&source, &local, &mut |_| {}).unwrap();
    let original = std::fs::read(&source).unwrap();
    let db = oblik_storage::open(&local).unwrap();
    oblik_storage::objects(&db).unwrap();
    db.execute_batch(
        "INSERT INTO src_table VALUES (9001,'Document9001','Проба','Проба','Документ',0);
         INSERT INTO object VALUES (x'11111111111111111111111111111111', 9001),
             (x'22222222222222222222222222222222', 9001);
         INSERT INTO ref VALUES (x'11111111111111111111111111111111', 'Перший'),
             (x'22222222222222222222222222222222', 'Другий');
         INSERT INTO own_doc VALUES (x'11111111111111111111111111111111', 'Проба', '{}', '1'),
             (x'22222222222222222222222222222222', 'Проба', '{}', '2');",
    )
    .unwrap();
    drop(db);
    let backups = || {
        std::fs::read_dir(dir.path())
            .unwrap()
            .filter(|e| {
                let name = e.as_ref().unwrap().file_name();
                name.to_string_lossy().contains(".before-oblik-")
            })
            .count()
    };
    let choices = export_choices(&local).unwrap();
    assert_eq!(choices.len(), 2);
    let first = choices.iter().find(|c| c.1.starts_with("Перший")).unwrap();

    let error = apply_selected(&source, &local, false, &[]).unwrap_err();
    assert!(error.to_string().contains("Перевірте вибір"), "{error}");
    assert_eq!(backups(), 0);

    let db = oblik_storage::open(&local).unwrap();
    db.execute_batch("UPDATE own_doc SET input = '{\"a\":1}' WHERE saved = '1'")
        .unwrap();
    drop(db);
    let error = apply_selected(&source, &local, false, std::slice::from_ref(&first.0)).unwrap_err();
    assert!(error.to_string().contains("змінилися"), "{error}");
    assert_eq!(backups(), 0);
    assert_eq!(std::fs::read(&source).unwrap(), original);

    let choices = export_choices(&local).unwrap();
    let second = choices.iter().find(|c| c.1.starts_with("Другий")).unwrap();
    let done = apply_selected(&source, &local, false, std::slice::from_ref(&second.0)).unwrap();
    assert_eq!(done.completed, 0);
    assert_eq!(done.lines.len(), 1, "{:?}", done.lines);
    assert_eq!(done.lines[0].0, "Другий");
    assert!(
        done.lines[0].1.starts_with("не перенесено"),
        "{:?}",
        done.lines
    );
    assert_eq!(backups(), 1);
    assert_eq!(std::fs::read(&source).unwrap(), original);
}
