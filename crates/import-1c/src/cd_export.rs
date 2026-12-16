//! Перенесення документів Oblik у копію файла `.1CD`.
//! Лише явна підстава дозволяє успадкувати значення попереднього документа.
use super::clone::{drop_blobs, number_text, refuse, set, value};
use super::{encode_number, encode_text, Database, FieldType, Table};
use oblik_storage::rusqlite::{params_from_iter, types::Value, Connection, OptionalExtension};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io;

/// Позначка типу «посилання» у складеному полі.
const REFERENCE: u8 = 8;

pub(super) fn sql(e: oblik_storage::rusqlite::Error) -> io::Error {
    io::Error::other(e.to_string())
}

/// Посилання в порядку байтів файла `.1CD` (зворотне до того, що робить імпорт).
pub(super) fn stored(id: &[u8]) -> Option<[u8; 16]> {
    let id: [u8; 16] = id.try_into().ok()?;
    let mut out = [0; 16];
    for i in 0..8 {
        out[i] = id[8 + i];
        out[15 - i] = id[i];
    }
    Some(out)
}

/// `2026-12-08 12:00:00` → сім байтів двійково-десяткової дати.
fn date(text: &str) -> Option<[u8; 7]> {
    let mut digits: Vec<u8> = text
        .bytes()
        .filter(u8::is_ascii_digit)
        .map(|b| b - b'0')
        .collect();
    if digits.len() == 8 {
        digits.resize(14, 0);
    }
    (digits.len() == 14).then(|| std::array::from_fn(|i| digits[2 * i] << 4 | digits[2 * i + 1]))
}

fn valid_date(s: &str) -> bool {
    if !s.is_ascii() || !matches!(s.len(), 10 | 19) {
        return false;
    }
    if &s[4..5] != "-" || &s[7..8] != "-" {
        return false;
    }
    if s.len() == 19 && (&s[10..11] != " " || &s[13..14] != ":" || &s[16..17] != ":") {
        return false;
    }
    let expected = if s.len() == 10 { 8 } else { 14 };
    if s.bytes().filter(u8::is_ascii_digit).count() != expected {
        return false;
    }
    let Some([a, b, month, day, hour, min, sec]) = date(s) else {
        return false;
    };
    // У файлі цифри десяткові, по дві в одному байті.
    let year = u16::from_be_bytes([a, b]);
    let number = |v: u8| (v >> 4) * 10 + (v & 15);
    let leap = number(b) & 3 == 0 && (b != 0 || number(a) & 3 == 0);
    let last = match month {
        0x02 if leap => 0x29,
        0x02 => 0x28,
        0x04 | 0x06 | 0x09 | 0x11 => 0x30,
        0x01..=0x12 => 0x31,
        _ => return false,
    };
    year != 0 && day > 0 && day <= last && hour <= 0x23 && min <= 0x59 && sec <= 0x59
}

pub(super) struct Column {
    pub(super) field: String,
    pub(super) name: String,
}

/// Таблиця бази Oblik разом з відповідною таблицею `.1CD`.
pub(super) struct Source {
    pub(super) id: i64,
    pub(super) columns: Vec<Column>,
    pub(super) target: String,
}

/// Значення рядка за назвами реквізитів.
pub(super) type Row = BTreeMap<String, (String, Value)>;

impl Source {
    fn rows(
        &self,
        base: &Connection,
        wanted: &HashSet<Vec<u8>>,
    ) -> io::Result<HashMap<Vec<u8>, Vec<Row>>> {
        let mut query = base
            .prepare(&format!("SELECT * FROM t{}", self.id))
            .map_err(sql)?;
        let mut found: HashMap<Vec<u8>, Vec<Row>> = HashMap::new();
        let mut rows = query.query([]).map_err(sql)?;
        while let Some(r) = rows.next().map_err(sql)? {
            let Value::Blob(key) = r.get::<_, Value>(0).map_err(sql)? else {
                continue;
            };
            if !wanted.contains(&key) {
                continue;
            }
            let mut row = Row::new();
            for (i, column) in self.columns.iter().enumerate() {
                let cell = r.get::<_, Value>(i).map_err(sql)?;
                row.insert(column.name.clone(), (column.field.clone(), cell));
            }
            found.entry(key).or_default().push(row);
        }
        Ok(found)
    }
}

pub(super) fn sources(base: &Connection, pattern: &str) -> io::Result<Vec<Source>> {
    let mut query = base
        .prepare("SELECT id, sql_name FROM src_table WHERE sql_name GLOB ?1 ORDER BY id")
        .map_err(sql)?;
    let tables: Vec<(i64, String)> = query
        .query_map([pattern], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(sql)?
        .collect::<Result<_, _>>()
        .map_err(sql)?;
    tables
        .into_iter()
        .map(|(id, name)| {
            let columns = base
                .prepare("SELECT field, name FROM src_column WHERE table_id = ?1 ORDER BY pos")
                .map_err(sql)?
                .query_map([id], |r| {
                    Ok(Column {
                        field: r.get(0)?,
                        name: r.get(1)?,
                    })
                })
                .map_err(sql)?
                .collect::<Result<_, _>>()
                .map_err(sql)?;
            Ok(Source {
                id,
                columns,
                target: format!("_{}", name.to_uppercase().replace('.', "_")),
            })
        })
        .collect()
}

/// Номер таблиці 1С, у якій лежить об'єкт.
pub(super) fn table_number(base: &Connection, id: &[u8]) -> Option<u32> {
    let name: String = base
        .query_row(
            "SELECT s.sql_name FROM object o JOIN src_table s ON s.id = o.table_id WHERE o.id = ?1",
            [id],
            |r| r.get(0),
        )
        .ok()?;
    name.trim_start_matches(|c: char| !c.is_ascii_digit())
        .parse()
        .ok()
}

/// Записує значення поля, якщо воно є, разом з позначкою «заповнено» там, де вона потрібна.
fn flagged(table: &Table, record: &mut [u8], name: &str, bytes: &[u8]) -> io::Result<()> {
    let Some(i) = table.field(name) else {
        return Ok(());
    };
    let mut out = vec![1; usize::from(table.fields[i].nullable)];
    out.extend_from_slice(bytes);
    set(table, record, name, &out)
}

/// Зразок для документа, створеного в Oblik з нуля: найсвіжіший проведений документ
/// того самого виду й виду операції, який не введений в Oblik.
fn pattern(base: &Connection, header: &Source, row: &Row, own: &[u8]) -> io::Result<[u8; 16]> {
    let position = |name: &str| header.columns.iter().position(|c| c.name == name);
    let date = position("Date_Time").ok_or_else(|| refuse("у документа немає дати"))?;
    let mut query = format!(
        "SELECT c0 FROM t{} WHERE c0 <> ?1 AND c0 NOT IN (SELECT id FROM own_doc)",
        header.id
    );
    let mut params = vec![Value::Blob(own.to_vec())];
    if let Some(posted) = position("Posted") {
        query += &format!(" AND c{posted} = 1");
    }
    if let (Some(kind), Some((_, value))) = (position("ВидОперации"), row.get("ВидОперации"))
    {
        query += &format!(" AND c{kind} IS ?2");
        params.push(value.clone());
    }
    query += &format!(" ORDER BY c{date} DESC LIMIT 1");
    base.query_row(&query, params_from_iter(params), |r| r.get::<_, Vec<u8>>(0))
        .optional()
        .map_err(sql)?
        .and_then(|id| stored(&id))
        .ok_or_else(|| refuse("у базі немає зразка такого виду операції"))
}

/// Готує шапку, рядок або запис журналу до накладання значень Oblik.
fn initial(table: &Table, template: &[u8], based: bool) -> io::Result<Vec<u8>> {
    if based {
        let mut record = template.to_vec();
        drop_blobs(table, &mut record);
        return Ok(record);
    }
    let mut record = vec![0; table.record];
    for field in &table.fields {
        let name = field.name.as_str();
        let range = field.offset..field.offset + field.size();
        let target = &mut record[range.clone()];
        if name == "_DOCUMENTTREF" {
            // Тип документа в журналі, без самого посилання.
            target.copy_from_slice(&template[range]);
            continue;
        }
        if field.nullable {
            continue;
        }
        match field.kind {
            FieldType::Number => target.copy_from_slice(&encode_number(field, 0)?),
            FieldType::Date => target.copy_from_slice(&[0, 1, 1, 1, 0, 0, 0]),
            FieldType::Varying => target.copy_from_slice(&encode_text(field, "")?),
            FieldType::Fixed => {
                for unit in target.as_chunks_mut::<2>().0 {
                    unit[0] = b' ';
                }
            }
            FieldType::Binary
            | FieldType::Bool
            | FieldType::Version
            | FieldType::Text
            | FieldType::Image => {}
        }
    }
    Ok(record)
}

/// Для нового документа не можна мовчки втрачати заповнені реквізити.
fn check_parts(base: &Connection, table: &Table, row: &Row) -> io::Result<()> {
    for (field, cell) in row.values() {
        let key = format!("_{}", field.to_uppercase());
        if *cell == Value::Null || matches!(field.as_str(), "ID" | "Document" | "_Owner") {
            continue;
        }
        if table.field(&format!("{key}_TYPE")).is_none()
            && table.field(&format!("{key}_RRREF")).is_none()
        {
            let index = table
                .field(&format!("{key}RREF"))
                .or_else(|| table.field(&key))
                .ok_or_else(|| refuse("у копії немає реквізиту нового документа"))?;
            let valid = match (table.fields[index].kind, cell) {
                (FieldType::Bool, Value::Integer(0 | 1))
                | (FieldType::Number, Value::Integer(_))
                | (FieldType::Fixed | FieldType::Varying, Value::Text(_)) => true,
                (FieldType::Date, Value::Text(s)) => valid_date(s),
                (FieldType::Binary, Value::Blob(id)) => id.len() == 16,
                (FieldType::Text, Value::Text(_)) => true,
                _ => false,
            };
            if !valid {
                return Err(refuse("неправильне значення реквізиту нового документа"));
            }
            continue;
        }
        if let Value::Blob(id) = cell {
            if id.len() == 16
                && table.field(&format!("{key}_TYPE")).is_some()
                && table.field(&format!("{key}_RRREF")).is_some()
                && table.field(&format!("{key}_RTREF")).is_some()
                && (id.as_slice() == [0; 16] || table_number(base, id).is_some())
            {
                continue;
            }
        }
        return Err(refuse("невідоме складене значення нового документа"));
    }
    Ok(())
}

/// Запис, що чекає вставки: таблиця, байти й тексти для сховища.
type Pending<'a> = (&'a Table, Vec<u8>, Vec<(usize, String)>);

/// Заповнені тексти без обмеження довжини (коментарі): номер поля й текст.
/// У запис лягає лише посилання на сховище, тож пишуться вони окремо від решти значень.
fn texts(table: &Table, row: &Row) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    for (field, cell) in row.values() {
        let name = format!("_{}", field.to_uppercase());
        let Some(i) = table.field(&name) else {
            continue;
        };
        if let (FieldType::Text, Value::Text(text)) = (table.fields[i].kind, cell) {
            if !text.is_empty() {
                found.push((i, text.clone()));
            }
        }
    }
    found
}

/// Пише одне значення Oblik у запис `.1CD`; чого не знає, те не чіпає.
fn put(
    base: &Connection,
    table: &Table,
    record: &mut [u8],
    field: &str,
    cell: &Value,
) -> io::Result<()> {
    let name = match field {
        "ID" | "Document" | "_Owner" => return Ok(()),
        other => format!("_{}", other.to_uppercase()),
    };
    if *cell == Value::Null {
        return Ok(());
    }
    // складене поле: вид значення, номер таблиці, посилання
    if table.field(&format!("{name}_RRREF")).is_some() {
        let Value::Blob(id) = cell else {
            return Ok(());
        };
        let Some(reference) = stored(id) else {
            return Ok(());
        };
        let number = table_number(base, id);
        // невідомо звідки значення, а в зразку посилання немає: поле лишається порожнім
        let filled = value(table, record, &format!("{name}_TYPE"))
            .is_none_or(|t| t.last() == Some(&REFERENCE));
        if number.is_none() && !filled {
            return Ok(());
        }
        flagged(table, record, &format!("{name}_RRREF"), &reference)?;
        flagged(table, record, &format!("{name}_TYPE"), &[REFERENCE])?;
        if let Some(number) = number {
            flagged(
                table,
                record,
                &format!("{name}_RTREF"),
                &number.to_be_bytes(),
            )?;
        }
        return Ok(());
    }
    let reference = format!("{name}RREF");
    let name = if table.field(&reference).is_some() {
        reference
    } else {
        name
    };
    let Some(i) = table.field(&name) else {
        return Ok(());
    };
    let f = &table.fields[i];
    let flag = usize::from(f.nullable);
    let bytes = match (f.kind, cell) {
        (FieldType::Bool, Value::Integer(n)) => {
            let mut out = vec![1; flag];
            out.push(u8::from(*n != 0));
            out
        }
        (FieldType::Number, Value::Integer(n)) => encode_number(f, *n)?,
        (FieldType::Fixed | FieldType::Varying, Value::Text(s)) => encode_text(f, s)?,
        (FieldType::Date, Value::Text(s)) => {
            let Some(d) = date(s) else {
                return Ok(());
            };
            let mut out = vec![1; flag];
            out.extend(d);
            out
        }
        (FieldType::Binary, Value::Blob(id)) => match stored(id) {
            Some(r) => {
                let mut out = vec![1; flag];
                out.extend(r);
                out
            }
            None => return Ok(()),
        },
        _ => return Ok(()),
    };
    set(table, record, &name, &bytes)
}

fn overlay(base: &Connection, table: &Table, record: &mut [u8], row: &Row) -> io::Result<()> {
    for (field, cell) in row.values() {
        put(base, table, record, field, cell)?;
    }
    Ok(())
}

// У копії може лишитися попередня редакція документа з тим самим ID.
// Перевіряємо записувані реквізити на буфері, не змінюючи файл 1С.
pub(super) fn verify_header(
    base: &Connection,
    source: &Source,
    table: &Table,
    id: &[u8],
    record: &[u8],
) -> io::Result<()> {
    let wanted = HashSet::from([id.to_vec()]);
    let mut found = source.rows(base, &wanted)?;
    let rows = found.remove(id).unwrap_or_default();
    let [row] = rows.as_slice() else {
        return Err(refuse("немає однозначного заголовка документа в Oblik"));
    };
    compare_header(base, table, record, row)
}

fn compare_header(base: &Connection, table: &Table, record: &[u8], row: &Row) -> io::Result<()> {
    let mut expected = record.to_vec();
    for (field, cell) in row.values() {
        if field.eq_ignore_ascii_case("Posted") || field.eq_ignore_ascii_case("Marked") {
            continue;
        }
        put(base, table, &mut expected, field, cell)?;
    }
    if expected != record {
        return Err(refuse("реквізити документа в 1С відрізняються від Oblik"));
    }
    Ok(())
}

/// Значення журналу беруться з шапки документа за назвами реквізитів.
fn journal_row(journal: &Source, header: &Row) -> Row {
    let mut row = Row::new();
    for column in &journal.columns {
        let from = match column.name.as_str() {
            "Валюта" => "ВалютаДокумента",
            "Доход" | "Расход" => "СуммаДокумента",
            "Posted" | "Marked" => continue,
            other => other,
        };
        if let Some((_, cell)) = header.get(from) {
            row.insert(column.name.clone(), (column.field.clone(), cell.clone()));
        }
    }
    row
}

/// Прибирає з рядка журналу суму того боку, якого в зразку немає.
fn one_side(table: &Table, template: &[u8], journal: &Source, row: &mut Row) {
    for name in ["Доход", "Расход"] {
        let Some(column) = journal.columns.iter().find(|c| c.name == name) else {
            continue;
        };
        let field = format!("_{}", column.field.to_uppercase());
        let empty = value(table, template, &field)
            .is_none_or(|b| b.iter().skip(1).all(|x| *x == 0) || b.first() == Some(&0));
        if empty {
            row.remove(name);
        }
    }
}

/// Підсумок перенесення одного документа.
pub struct Moved {
    pub number: String,
    pub result: Result<usize, String>,
    pub(super) ready: Option<Vec<u8>>,
}

// Відрізняємо наявний документ від відмови за станом, а не текстом помилки.
fn transfer_result(
    id: Vec<u8>,
    title: String,
    result: io::Result<Option<(String, usize)>>,
) -> Moved {
    match result {
        Ok(Some((number, rows))) => Moved {
            number,
            result: Ok(rows),
            ready: Some(id),
        },
        Ok(None) => Moved {
            number: title,
            result: Err("уже перенесений".into()),
            ready: Some(id),
        },
        Err(error) => Moved {
            number: title,
            result: Err(error.to_string()),
            ready: None,
        },
    }
}

#[test]
fn posting_eligibility_is_independent_of_message() {
    let new = transfer_result(vec![1], "A".into(), Ok(Some(("A".into(), 2))));
    let existing = transfer_result(vec![2], "A".into(), Ok(None));
    let error = refuse("уже перенесений");
    let failed = transfer_result(vec![3], "A".into(), Err(error));
    assert_eq!(existing.result, failed.result);
    let ids: Vec<_> = [new, existing, failed]
        .into_iter()
        .filter_map(|item| item.ready)
        .collect();
    assert_eq!(ids, [vec![1], vec![2]]);
}

struct Own {
    id: Vec<u8>,
    source: Option<String>,
}

pub(super) fn hex_bytes(text: &str) -> Option<Vec<u8>> {
    (text.len() == 32)
        .then(|| {
            (0..16)
                .map(|i| u8::from_str_radix(text.get(2 * i..2 * i + 2)?, 16).ok())
                .collect()
        })
        .flatten()
}

/// Значення рядка `"source":"…"` у записаному вводі.
pub(super) fn source_of(input: &str) -> Option<String> {
    let data: serde_json::Value = serde_json::from_str(input).ok()?;
    match data.as_object()?.get("source") {
        None => Some(String::new()),
        Some(value) => Some(value.as_str()?.to_owned()),
    }
}

// Рядки за однакового підсумку можуть стосуватися різних товарів чи сум.
fn compare_lines(
    base: &Connection,
    table: &Table,
    rows: &mut [Row],
    records: &mut [Vec<u8>],
) -> io::Result<()> {
    if records.len() != rows.len() {
        return Err(refuse("різна кількість рядків документа в Oblik і 1С"));
    }
    rows.sort_by_key(|line| match line.get("LineNo") {
        Some((_, Value::Integer(n))) => *n,
        _ => 0,
    });
    let key = table
        .fields
        .iter()
        .find(|f| f.name.starts_with("_LINENO"))
        .map_or("_KEYFIELD", |f| f.name.as_str());
    records.sort_by_key(|r| value(table, r, key).map(<[u8]>::to_vec));
    for (row, record) in rows.iter().zip(records.iter()) {
        let mut expected = record.clone();
        overlay(base, table, &mut expected, row)?;
        if expected != *record {
            return Err(refuse("рядки документа в 1С відрізняються від Oblik"));
        }
    }
    Ok(())
}

impl Database {
    pub(super) fn verify_parts(
        &mut self,
        base: &Connection,
        tables: &[Table],
        own: &[u8],
        kind: u32,
        header: &Source,
    ) -> io::Result<()> {
        let wanted = HashSet::from([own.to_vec()]);
        let id = stored(own).ok_or_else(|| refuse("неправильне посилання"))?;
        let owner = format!("{}_IDRREF", header.target);
        for part in sources(base, &format!("Document{kind}.*"))? {
            let mut rows = part.rows(base, &wanted)?.remove(own).unwrap_or_default();
            let Some(table) = tables.iter().find(|t| t.name == part.target) else {
                if rows.is_empty() {
                    continue;
                }
                return Err(refuse("у копії немає заповненої табличної частини"));
            };
            let mut records = self.matching(table, &owner, &id)?;
            compare_lines(base, table, &mut rows, &mut records)?;
        }
        Ok(())
    }

    /// Переносить усі введені в Oblik документи, яких у копії ще немає.
    /// Зразок визначає структуру, а підстава дозволяє копіювати дані.
    pub fn export_documents(&mut self, base: &Connection) -> io::Result<Vec<Moved>> {
        let mut query = base
            .prepare("SELECT id, input FROM own_doc ORDER BY saved, rowid")
            .map_err(sql)?;
        let own: Vec<Own> = query
            .query_map([], |r| {
                Ok(Own {
                    id: r.get(0)?,
                    source: source_of(&r.get::<_, String>(1)?),
                })
            })
            .map_err(sql)?
            .collect::<Result<_, _>>()
            .map_err(sql)?;
        oblik_storage::objects(base).map_err(|e| io::Error::other(e.to_string()))?;
        let tables = self.tables()?;
        let mut done = Vec::new();
        for document in own {
            let number = super::apply::title(base, &document.id);
            let result = self.export_one(base, &tables, &document);
            done.push(transfer_result(document.id, number, result));
        }
        Ok(done)
    }

    fn export_one(
        &mut self,
        base: &Connection,
        tables: &[Table],
        own: &Own,
    ) -> io::Result<Option<(String, usize)>> {
        let kind = table_number(base, &own.id).ok_or_else(|| refuse("вид документа невідомий"))?;
        let header = sources(base, &format!("Document{kind}"))?
            .pop()
            .ok_or_else(|| refuse("це не документ"))?;
        let find = |name: &str| tables.iter().find(|t| t.name == name);
        let table = find(&header.target).ok_or_else(|| refuse("такої таблиці в копії немає"))?;
        let wanted = HashSet::from([own.id.clone()]);
        let row = header
            .rows(base, &wanted)?
            .remove(&own.id)
            .and_then(|mut r| r.pop())
            .ok_or_else(|| refuse("документ порожній"))?;
        let id = stored(&own.id).ok_or_else(|| refuse("неправильне посилання"))?;
        if !self.matching(table, "_IDRREF", &id)?.is_empty() {
            return Ok(None);
        }
        // копія наявного документа бере його за зразок, документ з нуля — найсвіжіший того ж виду
        let origin = own
            .source
            .as_deref()
            .ok_or_else(|| refuse("пошкоджено дані про підставу документа"))?;
        let copied = hex_bytes(origin).and_then(|b| stored(&b));
        if copied.is_none() && !origin.is_empty() {
            return Err(refuse("неправильне посилання на підставу"));
        }
        let source = match copied {
            Some(source) => source,
            None => pattern(base, &header, &row, &own.id)?,
        };
        let template = self
            .matching(table, "_IDRREF", &source)?
            .pop()
            .ok_or_else(|| refuse("зразка в копії 1С немає"))?;

        // У новому документі зразок потрібен лише для будови запису.
        // Навіть якщо користувач не заповнив «Прийнято від», це поле
        // не повинно отримати ім’я з попереднього ордера. Переносити
        // значення дозволяє тільки явно вибрана підстава.
        let mut record = initial(table, &template, copied.is_some())?;
        if copied.is_none() {
            check_parts(base, table, &row)?;
        }
        overlay(base, table, &mut record, &row)?;
        if copied.is_none() {
            let d = value(table, &record, "_DATE_TIME")
                .filter(|d| d.len() == 7 && d[..2] != [0, 1])
                .ok_or_else(|| refuse("немає дати нового документа"))?;
            let year = [d[0], d[1], 1, 1, 0, 0, 0];
            set(table, &mut record, "_NUMBERPREFIX", &year)?;
            if number_text(table, &record).trim().is_empty() {
                return Err(refuse("немає номера нового документа"));
            }
        }
        set(table, &mut record, "_IDRREF", &id)?;
        set(table, &mut record, "_POSTED", &[0])?;
        set(table, &mut record, "_MARKED", &[0])?;
        self.next_version(table, &mut record)?;
        let number = number_text(table, &record);
        let prefix = value(table, &record, "_NUMBERPREFIX").map(<[u8]>::to_vec);
        let mut taken = false;
        self.records(table, &mut |_, r, _| {
            taken |= number_text(table, r) == number
                && value(table, r, "_NUMBERPREFIX").map(<[u8]>::to_vec) == prefix;
            Ok(())
        })?;
        if taken {
            return Err(refuse("такий номер у копії 1С уже є"));
        }
        let mut rows: Vec<Pending> = vec![(table, record, texts(table, &row))];

        let owner = format!("{}_IDRREF", header.target);
        for part in sources(base, &format!("Document{kind}.*"))? {
            let mut lines = part
                .rows(base, &wanted)?
                .remove(&own.id)
                .unwrap_or_default();
            lines.sort_by_key(|l| match l.get("LineNo") {
                Some((_, Value::Integer(n))) => *n,
                _ => 0,
            });
            if lines.is_empty() {
                continue;
            }
            let table = find(&part.target)
                .ok_or_else(|| refuse("у копії немає заповненої табличної частини"))?;
            let templates = self.matching(table, &owner, &source)?;
            if templates.is_empty() {
                return Err(refuse("у зразка немає такої табличної частини"));
            }
            for (i, line) in lines.iter().enumerate() {
                let sample = &templates[i.min(templates.len() - 1)];
                let mut record = initial(table, sample, copied.is_some())?;
                if copied.is_none() {
                    check_parts(base, table, line)?;
                }
                overlay(base, table, &mut record, line)?;
                set(table, &mut record, &owner, &id)?;
                // номер рядка в межах документа, як нумерує 1С
                set(
                    table,
                    &mut record,
                    "_KEYFIELD",
                    &(i as u32 + 1).to_be_bytes(),
                )?;
                self.next_version(table, &mut record)?;
                rows.push((table, record, texts(table, line)));
            }
        }

        for journal in sources(base, "DocumentJournal*")? {
            let Some(table) = find(&journal.target) else {
                continue;
            };
            for template in self.matching(table, "_DOCUMENTRREF", &source)? {
                let mut record = initial(table, &template, copied.is_some())?;
                let mut values = journal_row(&journal, &row);
                one_side(table, &template, &journal, &mut values);
                if copied.is_none() {
                    check_parts(base, table, &values)?;
                }
                overlay(base, table, &mut record, &values)?;
                set(table, &mut record, "_DOCUMENTRREF", &id)?;
                set(table, &mut record, "_POSTED", &[0])?;
                set(table, &mut record, "_MARKED", &[0])?;
                self.next_version(table, &mut record)?;
                rows.push((table, record, texts(table, &values)));
            }
        }
        let count = rows.len();
        for (table, row, _) in &rows {
            self.can_insert(table, row)?;
        }
        for (table, mut row, texts) in rows {
            for (i, text) in texts {
                let bytes: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
                let value = self.append_blob(table, &bytes)?;
                let field = &table.fields[i];
                let end = field.offset + field.size();
                row[end - 8..end].copy_from_slice(&value);
                if field.nullable {
                    row[field.offset] = 1;
                }
            }
            self.insert_record(table, &row)?;
        }
        Ok(Some((number, count)))
    }

    /// Значення рядка бази Oblik поверх запису `.1CD`.
    pub(super) fn overlay_row(
        &mut self,
        base: &Connection,
        table: &Table,
        record: &mut [u8],
        row: &Row,
    ) -> io::Result<()> {
        overlay(base, table, record, row)
    }

    /// Самоперевірка кодування: значення з Oblik накладаються на ті самі записи `.1CD`,
    /// з яких їх імпортовано. Повертає (перевірено рядків, поле → скільки разів змінилось).
    pub fn check_export(
        &mut self,
        base: &Connection,
        pattern: &str,
        last: usize,
    ) -> io::Result<(usize, BTreeMap<String, usize>)> {
        let tables = self.tables()?;
        let mut checked = 0;
        let mut changed = BTreeMap::new();
        for source in sources(base, pattern)? {
            let Some(table) = tables.iter().find(|t| t.name == source.target) else {
                continue;
            };
            let key = [
                format!("{}_IDRREF", source.target.split("_VT").next().unwrap_or("")),
                "_IDRREF".to_string(),
                "_DOCUMENTRREF".to_string(),
            ]
            .into_iter()
            .find(|k| table.field(k).is_some())
            .ok_or_else(|| refuse("немає поля посилання"))?;
            let mut records = Vec::new();
            self.records(table, &mut |_, r, _| {
                records.push(r.to_vec());
                Ok(())
            })?;
            let records = &records[records.len().saturating_sub(last)..];
            let id = |r: &[u8]| {
                // імпорт переставляє байти посилання; зворотна перестановка — те саме
                let s = value(table, r, &key).unwrap_or(&[]);
                let mut out = vec![0; 16];
                if s.len() == 16 {
                    for i in 0..8 {
                        out[i] = s[15 - i];
                        out[8 + i] = s[i];
                    }
                }
                out
            };
            let wanted = records.iter().map(|r| id(r)).collect();
            let rows = source.rows(base, &wanted)?;
            let mut seen: HashMap<Vec<u8>, usize> = HashMap::new();
            let mut ordered: Vec<&Vec<u8>> = records.iter().collect();
            let line = table
                .fields
                .iter()
                .find(|f| f.name.starts_with("_LINENO"))
                .map(|f| f.name.clone());
            if let Some(line) = &line {
                ordered.sort_by_key(|r| value(table, r, line).map(<[u8]>::to_vec));
            }
            for record in ordered {
                let key = id(record);
                let n = seen.entry(key.clone()).or_default();
                let mut lines: Vec<&Row> = rows.get(&key).into_iter().flatten().collect();
                lines.sort_by_key(|l| match l.get("LineNo") {
                    Some((_, Value::Integer(n))) => *n,
                    _ => 0,
                });
                let Some(row) = lines.get(*n) else {
                    continue;
                };
                *n += 1;
                let mut new = record.clone();
                overlay(base, table, &mut new, row)?;
                checked += 1;
                for f in &table.fields {
                    let at = f.offset..f.offset + f.size();
                    if new[at.clone()] != record[at] {
                        *changed
                            .entry(format!("{}.{}", table.name, f.name))
                            .or_default() += 1;
                    }
                }
            }
        }
        Ok((checked, changed))
    }
}

#[cfg(test)]
#[path = "cd_export_tests.rs"]
mod tests;
