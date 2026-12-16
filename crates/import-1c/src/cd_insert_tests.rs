use super::*;
use crate::cd::{OBJECT, SIGNATURE};

/// Вигаданий файл: одна таблиця з посиланням і номером та два індекси.
struct Sample {
    pages: Vec<[u8; PAGE]>,
}

impl Sample {
    fn page(&mut self) -> u32 {
        self.pages.push([0; PAGE]);
        self.pages.len() as u32 - 1
    }

    fn put(&mut self, page: u32, at: usize, data: &[u8]) {
        self.pages[page as usize][at..at + data.len()].copy_from_slice(data);
    }

    fn object(&mut self, data: &[u8], head: Option<u32>) -> u32 {
        let head = head.unwrap_or_else(|| self.page());
        let slots = self.page();
        let mut count = 0u32;
        for chunk in data.chunks(PAGE) {
            let p = self.page();
            self.put(p, 0, chunk);
            self.put(slots, 4 + count as usize * 4, &p.to_le_bytes());
            count += 1;
        }
        self.put(slots, 0, &count.to_le_bytes());
        self.put(head, 0, OBJECT);
        self.put(head, 8, &(data.len() as u32).to_le_bytes());
        self.put(head, 24, &slots.to_le_bytes());
        head
    }
}

const RECORD: usize = 1 + 16 + 22;

fn record(id: u8, number: &str) -> Vec<u8> {
    let mut out = vec![0];
    out.extend([id; 16]);
    let text = format!("{number:<11}");
    out.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
    out
}

fn empty_leaf(mask: u32) -> Vec<u8> {
    let mut page = vec![0; PAGE];
    page[0] = 2;
    page[4..12].fill(0xff);
    page[14..18].copy_from_slice(&mask.to_le_bytes());
    for (at, value) in [
        (18, 0xffu16),
        (20, 0xff),
        (22, 16),
        (24, 8),
        (26, 8),
        (28, 4),
    ] {
        page[at..at + 2].copy_from_slice(&value.to_le_bytes());
    }
    page
}

/// Індекс: вузол з одним елементом над листком з одним записом.
fn index(keys: &[Vec<u8>], mask: u32) -> Vec<u8> {
    let mut out = vec![0; PAGE];
    let mut at = PAGE;
    for (i, key) in keys.iter().enumerate() {
        out[4 + 4 * i..8 + 4 * i].copy_from_slice(&(at as u32).to_le_bytes());
        let (node, leaf) = (at + PAGE, at + 2 * PAGE);
        let mut head = vec![0; PAGE];
        head[..4].copy_from_slice(&(node as u32).to_le_bytes());
        head[4..6].copy_from_slice(&(key.len() as u16).to_le_bytes());
        let mut above = vec![0; PAGE];
        above[0] = 1;
        above[2] = 1;
        above[12..12 + key.len()].copy_from_slice(key);
        let tail = 12 + key.len();
        above[tail..tail + 4].copy_from_slice(&1u32.to_be_bytes());
        above[tail + 4..tail + 8].copy_from_slice(&(leaf as u32).to_be_bytes());
        let first = leaf_page(&empty_leaf(mask), &[(key.clone(), 1)], key.len()).unwrap();
        out.extend(head);
        out.extend(above);
        out.extend(first);
        at += 3 * PAGE;
    }
    out
}

fn padded(parts: &[&[u8]], length: usize) -> Vec<u8> {
    let mut key = parts.concat();
    key.resize(length, 0);
    key
}

/// Файл, у якому дані займають майже всю сторінку.
fn file(mask: u32) -> (tempfile::TempDir, std::path::PathBuf) {
    let mut f = Sample {
        pages: vec![[0; PAGE]; 3],
    };
    f.put(0, 0, SIGNATURE);
    f.put(0, 8, &[8, 2, 14, 0]);
    let mut data = vec![1; RECORD];
    for n in 1..=104u8 {
        data.extend(record(n, "тр000000001"));
    }
    let data = f.object(&data, None);
    let first = record(1, "тр000000001");
    let number = number_key(&first[17..]).unwrap();
    let keys = [first[1..17].to_vec(), padded(&[&number, &first[1..17]], 51)];
    let index = f.object(&index(&keys, mask), None);
    let text = format!(
        "{{\"_DOCUMENT1\",0,\n{{\"Fields\",\n{{\"_IDRREF\",\"B\",0,16,0,\"CS\"}},\n{{\"_NUMBER\",\"NC\",0,11,0,\"CI\"}}\n}},\n{{\"Indexes\",\n{{\"_IDRREFIDX\",1,\n{{\"_IDRREF\",16}}\n}},\n{{\"BYNUM\",0,\n{{\"_NUMBER\",11}},\n{{\"_IDRREF\",16}}\n}}\n}},\n{{\"Files\",{data},0,{index}}}\n}}"
    );
    let mut root = vec![0; 32];
    root.extend(1u32.to_le_bytes());
    root.extend(f.object(text.as_bytes(), None).to_le_bytes());
    f.object(&root, Some(2));
    let count = f.pages.len() as u32;
    f.put(0, 12, &count.to_le_bytes());
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("copy.1CD");
    std::fs::write(&path, f.pages.concat()).unwrap();
    (dir, path)
}

/// Листок індексу `i` та ключ у вузлі над ним.
fn read_index(db: &mut Database, table: &Table, i: usize, length: usize) -> (Vec<u32>, Vec<u8>) {
    let object = db.object(table.index).unwrap();
    let base = (PAGE * (1 + 3 * i)) as u64;
    let mut page = vec![0; PAGE];
    db.read(&object, base + 2 * PAGE as u64, &mut page).unwrap();
    let numbers = leaf_entries(&page, length)
        .unwrap()
        .into_iter()
        .map(|(_, n)| n)
        .collect();
    db.read(&object, base + PAGE as u64, &mut page).unwrap();
    (numbers, page[12..12 + length].to_vec())
}

#[test]
fn inserts_a_record_with_its_keys_and_grows_the_file() {
    let (_dir, path) = file(0xffff);
    let before = std::fs::metadata(&path).unwrap().len();
    let mut db = Database::open_rw(&path).unwrap();
    let table = db.tables().unwrap().remove(0);
    let new = record(200, "тр000000999");
    assert_eq!(db.insert_record(&table, &new).unwrap(), 105);

    assert_eq!(
        std::fs::metadata(&path).unwrap().len(),
        before + PAGE as u64
    );
    let mut db = Database::open(&path).unwrap();
    let table = db.tables().unwrap().remove(0);
    let mut records = Vec::new();
    db.records(&table, &mut |_, r, _| {
        records.push(r.to_vec());
        Ok(())
    })
    .unwrap();
    assert_eq!(records.len(), 105);
    assert_eq!(records.last(), Some(&new));
    let (numbers, top) = read_index(&mut db, &table, 0, 16);
    assert_eq!(numbers, [1, 105]);
    // новий найбільший ключ піднявся у вузол
    assert_eq!(top, new[1..17]);
    let (numbers, top) = read_index(&mut db, &table, 1, 51);
    assert_eq!(numbers, [1, 105]);
    assert_eq!(
        top,
        padded(&[&number_key(&new[17..]).unwrap(), &new[1..17]], 51)
    );
}

#[test]
fn refuses_before_writing_anything() {
    // невідомий вид тексту в номері
    let (_dir, path) = file(0xffff);
    let before = std::fs::read(&path).unwrap();
    let mut db = Database::open_rw(&path).unwrap();
    let table = db.tables().unwrap().remove(0);
    assert!(db.insert_record(&table, &record(200, "AB-1")).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), before);
}

#[test]
fn a_narrow_page_gets_wider_entries() {
    let (_dir, path) = file(63);
    let mut db = Database::open_rw(&path).unwrap();
    let table = db.tables().unwrap().remove(0);
    db.insert_record(&table, &record(200, "тр000000999"))
        .unwrap();
    let (numbers, _) = read_index(&mut db, &table, 0, 16);
    assert_eq!(numbers, [1, 105]);
}

#[test]
fn a_packed_leaf_reads_back_the_same_keys() {
    let keys: Vec<(Vec<u8>, u32)> = [[1, 2, 0, 0], [1, 2, 3, 0], [1, 2, 3, 0], [9, 0, 0, 0]]
        .iter()
        .zip(1..)
        .map(|(k, n)| (k.to_vec(), n))
        .collect();
    let page = leaf_page(&empty_leaf(0xffff), &keys, 4).unwrap();
    assert_eq!(page.len(), PAGE);
    assert_eq!(leaf_entries(&page, 4).unwrap(), keys);
}

/// Обходить дерево: повертає всі записи по порядку й перевіряє ключі у вузлах.
fn walk(
    db: &mut Database,
    object: &super::super::Object,
    at: u64,
    length: usize,
) -> Vec<(Vec<u8>, u32)> {
    let mut page = vec![0; PAGE];
    db.read(object, at, &mut page).unwrap();
    if page[0] & 2 != 0 {
        return leaf_entries(&page, length).unwrap();
    }
    let mut out = Vec::new();
    for i in 0..usize::from(u16_at(&page, 2)) {
        let e = 12 + i * (length + 8);
        let child = u64::from(be_at(&page, e + length + 4));
        let below = walk(db, object, child, length);
        let top = (page[e..e + length].to_vec(), be_at(&page, e + length));
        assert_eq!(below.last(), Some(&top), "ключ у вузлі");
        out.extend(below);
    }
    out
}

#[test]
fn full_pages_split_up_to_a_new_root() {
    let (_dir, path) = file(0xffff);
    let mut db = Database::open_rw(&path).unwrap();
    let table = db.tables().unwrap().remove(0);
    for i in 0..13_000u32 {
        let mut new = record(0, "тр000000999");
        // посилання в перемішаному порядку, щоб ділились і середні сторінки
        let id = i.wrapping_mul(2_654_435_761).to_be_bytes().repeat(4);
        new[1..17].copy_from_slice(&id);
        db.insert_record(&table, &new).unwrap();
    }
    let object = db.object(table.index).unwrap();
    for (i, length) in [16, 51].into_iter().enumerate() {
        let mut heads = [0; 12];
        db.read(&object, 0, &mut heads).unwrap();
        let head = u64::from(u32_at(&heads, 4 + 4 * i));
        let mut root = [0; 4];
        db.read(&object, head, &mut root).unwrap();
        let all = walk(
            &mut db,
            &object,
            u64::from(u32::from_le_bytes(root)),
            length,
        );
        assert_eq!(all.len(), 13_001);
        assert!(all.windows(2).all(|w| w[0] < w[1]), "порядок ключів");
    }
}

#[test]
fn deletes_records_and_their_keys() {
    let (_dir, path) = file(0xffff);
    let mut db = Database::open_rw(&path).unwrap();
    let table = db.tables().unwrap().remove(0);
    let record_of = |i: u32| {
        let mut new = record(0, "тр000000999");
        new[1..17].copy_from_slice(&i.wrapping_mul(2_654_435_761).to_be_bytes().repeat(4));
        new
    };
    // стільки, щоб дерева стали багаторівневими, а частина листків спорожніла
    let added: Vec<u32> = (1..=2_000u32)
        .map(|i| db.insert_record(&table, &record_of(i)).unwrap())
        .collect();
    for number in added.iter().take(1_500) {
        db.delete_record(&table, *number).unwrap();
    }
    assert!(db.delete_record(&table, added[0]).is_err());
    let mut live = 0;
    db.records(&table, &mut |_, _, _| {
        live += 1;
        Ok(())
    })
    .unwrap();
    assert_eq!(live, 104 + 500);
    let object = db.object(table.index).unwrap();
    for (i, length) in [16, 51].into_iter().enumerate() {
        let mut heads = [0; 12];
        db.read(&object, 0, &mut heads).unwrap();
        let head = u64::from(u32_at(&heads, 4 + 4 * i));
        let mut root = [0; 4];
        db.read(&object, head, &mut root).unwrap();
        let all = walk(
            &mut db,
            &object,
            u64::from(u32::from_le_bytes(root)),
            length,
        );
        // у вигаданому файлі в індексі був один давній ключ і 500 нових
        assert_eq!(all.len(), 501);
        assert!(all.windows(2).all(|w| w[0] < w[1]), "порядок ключів");
    }
}

/// Окремий зразок для наскрізного експорту: кожна таблиця має свою мітку.
fn scratch_file(path: &std::path::Path) {
    let mut f = Sample {
        pages: vec![[0; PAGE]; 3],
    };
    f.put(0, 0, SIGNATURE);
    f.put(0, 8, &[8, 2, 14, 0]);
    let mut root = vec![0; 32];
    root.extend(3u32.to_le_bytes());
    let mut header = record(1, "AA000000001");
    header.extend([0x20, 0x25, 1, 1, 0, 0, 0, 1, 0]);
    header.extend([0xa1; 16]);
    header.extend([0xa2; 10]);
    let mut line = vec![0];
    line.extend([1; 16]);
    line.extend([0, 0, 0, 1]);
    line.extend([0xb1; 16]);
    let mut journal = vec![0, 0, 0, 0, 1];
    journal.extend([1; 16]);
    journal.extend([0xc1; 16]);
    for (name, fields, row) in [
        (
            "_DOCUMENT1",
            r#"{"_IDRREF","B",0,16,0,"CS"},
{"_NUMBER","NC",0,11,0,"CI"},
{"_DATE_TIME","DT",0,0,0,"CS"},
{"_POSTED","L",0,0,0,"CS"},
{"_MARKED","L",0,0,0,"CS"},
{"_FLD1RREF","B",0,16,0,"CS"},
{"_FLD2","NVC",0,4,0,"CI"}"#,
            header,
        ),
        (
            "_DOCUMENT1_VT2",
            r#"{"_DOCUMENT1_IDRREF","B",0,16,0,"CS"},
{"_KEYFIELD","B",0,4,0,"CS"},
{"_FLD3RREF","B",0,16,0,"CS"}"#,
            line,
        ),
        (
            "_DOCUMENTJOURNAL3",
            r#"{"_DOCUMENTTREF","B",0,4,0,"CS"},
{"_DOCUMENTRREF","B",0,16,0,"CS"},
{"_FLD4RREF","B",0,16,0,"CS"}"#,
            journal,
        ),
    ] {
        let mut records = vec![0; row.len()];
        records[0] = 1;
        records.extend(row);
        let data = f.object(&records, None);
        let schema = format!(
            "{{\"{name}\",0,\n{{\"Fields\",\n{fields}\n}},\n{{\"Indexes\"}},\n{{\"Files\",{data},0,0}}\n}}"
        );
        root.extend(f.object(schema.as_bytes(), None).to_le_bytes());
    }
    f.object(&root, Some(2));
    let count = f.pages.len() as u32;
    f.put(0, 12, &count.to_le_bytes());
    std::fs::write(path, f.pages.concat()).unwrap();
}

#[test]
fn scratch_export_round_trip_without_foreign_fields() {
    use crate::cd::clone::value;

    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("scratch.1CD");
    scratch_file(&file);
    let path = dir.path().join("test.oblik");
    oblik_storage::create(&path).unwrap();
    let c = oblik_storage::open(&path).unwrap();
    c.execute_batch(
        "INSERT INTO src_table VALUES
         (1,'Document1','A','A','Документ',2),
         (2,'Document1.VT2','B','B','B',2),
         (3,'DocumentJournal3','C','C','C',1);
         INSERT INTO src_column VALUES
         (1,0,'ID','ID','ID','ref',0),
         (1,1,'Number','Number','Number','str',0),
         (1,2,'Date_Time','Date_Time','Date','date',0),
         (1,3,'Posted','Posted','Posted','bool',0),
         (1,4,'Fld1','Private','Private','ref',0),
         (2,0,'_Owner','_Owner','Owner','ref',0),
         (2,1,'Fld3','Private','Private','ref',0),
         (3,0,'Document','Document','Document','ref',0),
         (3,1,'Fld4','Private','Private','ref',0);
         CREATE TABLE t1(c0 BLOB,c1 TEXT,c2 TEXT,c3 INTEGER,c4 BLOB);
         CREATE TABLE t2(c0 BLOB,c1 BLOB);
         INSERT INTO t1 VALUES
         (x'01010101010101010101010101010101','AA000000001','2025-01-01',1,NULL),
         (x'02020202020202020202020202020202','AA000000002','2026-01-01',1,NULL);
         INSERT INTO t2 VALUES
         (x'02020202020202020202020202020202',NULL),
         (x'02020202020202020202020202020202',NULL);
         INSERT INTO own_doc SELECT c0,'A','{}','' FROM t1 WHERE c1='AA000000002';",
    )
    .unwrap();
    {
        let mut db = Database::open_rw(&file).unwrap();
        let original = std::fs::read(&file).unwrap();
        for (bad, reset) in [
            ("UPDATE t1 SET c4=x'01'", "UPDATE t1 SET c4=NULL"),
            (
                "UPDATE t1 SET c2='2026-02-29' WHERE c1='AA000000002'",
                "UPDATE t1 SET c2='2026-01-01' WHERE c1='AA000000002'",
            ),
            ("UPDATE t2 SET c1=x'01'", "UPDATE t2 SET c1=NULL"),
        ] {
            c.execute_batch(bad).unwrap();
            let rejected = db.export_documents(&c).unwrap().remove(0);
            assert!(rejected.result.is_err());
            assert_eq!(std::fs::read(&file).unwrap(), original);
            c.execute_batch(reset).unwrap();
        }
        let moved = db.export_documents(&c).unwrap().remove(0);
        assert_eq!(moved.result.unwrap(), 4);
    }
    let mut db = Database::open(&file).unwrap();
    let tables = db.tables().unwrap();
    for table in &tables {
        db.verify_table(table).unwrap();
    }
    for (table, owner, field, count) in [
        (&tables[0], "_IDRREF", "_FLD1RREF", 1),
        (&tables[1], "_DOCUMENT1_IDRREF", "_FLD3RREF", 2),
        (&tables[2], "_DOCUMENTRREF", "_FLD4RREF", 1),
    ] {
        let rows = db.matching(table, owner, &[2; 16]).unwrap();
        assert_eq!(rows.len(), count);
        for row in &rows {
            assert_eq!(value(table, row, field).unwrap(), &[0; 16]);
        }
        if count == 2 {
            assert_eq!(value(table, &rows[1], "_KEYFIELD").unwrap(), &[0, 0, 0, 2]);
        }
    }
    let h = &tables[0];
    let row = db.matching(h, "_IDRREF", &[2; 16]).unwrap().remove(0);
    assert_eq!(value(h, &row, "_POSTED").unwrap(), &[0]);
    assert_eq!(value(h, &row, "_FLD2").unwrap(), b"\0\0 \0 \0 \0 \0");
    assert_eq!(crate::cd::clone::number_text(h, &row), "AA000000002");
}

#[test]
fn inconsistent_page_counts_stop_writes() {
    let (_dir, path) = file(0xffff);
    let original = std::fs::read(&path).unwrap();
    for mut bytes in [original.clone(), original[..original.len() - 1].to_vec()] {
        if bytes.len() == original.len() {
            bytes[12..16].copy_from_slice(&1u32.to_le_bytes());
        }
        std::fs::write(&path, &bytes).unwrap();
        assert!(Database::open_rw(&path).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
    }
}

#[test]
fn refuses_inconsistent_leaf_widths() {
    let mut page = empty_leaf(0xffff);
    page[22..24].copy_from_slice(&64u16.to_le_bytes());
    assert!(leaf_entries(&page, 16).is_err());
}

#[test]
fn detects_incomplete_index_and_free_list_cycle() {
    let (_dir, path) = file(0xffff);
    let mut db = Database::open_rw(&path).unwrap();
    let t = db.tables().unwrap().remove(0);
    let data = db.object(t.data).unwrap();
    db.write(&data, 1, &[0; 4]).unwrap();
    // У цій тестовій таблиці індексовано лише перший рядок зі 104.
    let err = db.verify_table(&t).unwrap_err();
    assert!(err.to_string().contains("живого запису"));
    db.write(&data, 1, &[1, 0, 0, 0]).unwrap();
    db.write(&data, RECORD as u64, &[1, 1, 0, 0, 0]).unwrap();
    let err = db.verify_table(&t).unwrap_err();
    assert!(err.to_string().contains("цикл"));
}

/// Ліва частина ключа не бере з попереднього його кінцевих нулів: їх у сторінці немає.
/// Саме так кодує 1С; інакше chdbfl бачить неузгодженість даних та індексів.
#[test]
fn shared_prefix_stops_before_trailing_zeros_of_previous_key() {
    // Дата 2026-06-05 18:00:00 і та сама мить на секунду пізніше.
    let first = vec![0x20, 0x26, 0x06, 0x05, 0x18, 0, 0];
    let second = vec![0x20, 0x26, 0x06, 0x05, 0x18, 0, 1];
    let entries = vec![(first.clone(), 1), (second.clone(), 2)];
    let page = leaf_page(&empty_leaf(0xffff), &entries, 7).unwrap();
    assert_eq!(leaf_entries(&page, 7).unwrap(), entries);
    // елемент: номер (16 біт), скільки взято з попереднього (8), скільки нулів у кінці (8)
    let at = LEAF_HEADER + 4;
    let entry = u32::from_le_bytes([page[at], page[at + 1], page[at + 2], page[at + 3]]);
    assert_eq!(((entry >> 16) & 0xff, entry >> 24), (5, 0));
}
