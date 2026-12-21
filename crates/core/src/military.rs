//! Військовий облік працівників: профіль із витягів Реєстру військовозобов’язаних.
//!
//! Витяг — книга XLSX, отримана в «Дії». Перегляд нічого не пише в базу. Застосування
//! записує профіль особи, журнал імпорту й знімок розібраних значень. Паспорти, адреси та
//! інші реквізити, що не потрібні для військового обліку, не зберігаються.

use crate::{hex, meta, Skipped};
use oblik_storage::rusqlite::{types::Value, Connection, OptionalExtension};
use oblik_storage::{Error, Result};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};
use std::io::Read;

const BAD_BOOK: &str = "Це не книга XLSX або файл пошкоджено.";
const TOO_BIG: &str = "Файл завеликий для розбору.";
const NO_SHEET: &str = "У книзі немає аркуша з даними.";
const NO_FORM: &str =
    "Не схоже на витяг із Реєстру військовозобов’язаних: перевірте форму й заголовки.";
const NO_PEOPLE: &str = "У базі немає довідника фізичних осіб: перенесіть базу з 1С.";
const BAD_MODE: &str = "Невідомий режим імпорту.";
const NO_SNAPSHOT: &str = "Знімок розібраних значень не записано.";

const NOBODY: &str = "Немає особи з таким РНОКПП або з таким ім’ям і датою народження.";
const MANY: &str = "Підходить кілька осіб: зіставте вручну.";
const CONFLICT: &str =
    "Дані суперечать картці особи (дата народження чи РНОКПП): рядок не застосовано.";
const NO_KEY: &str = "У рядку немає ні РНОКПП, ні імені з датою народження.";

/// Найбільший розмір розпакованої частини книги.
const LIMIT: usize = 64 * 1024 * 1024;
/// Найбільше рядків, які читаються з аркуша.
const ROWS: usize = 100_000;

/// Поля профілю: ключ у базі та назва для вікна.
const FIELDS: [(&str, &str); 12] = [
    ("registry_id", "Ідентифікатор у Реєстрі"),
    ("account_type", "Вид обліку особи"),
    ("account_status", "Статус обліку особи"),
    ("reservist", "Належність до резервістів"),
    ("booking", "Бронювання"),
    ("booking_until", "Дата кінця бронювання"),
    ("deferment_reason", "Причина відстрочки"),
    ("deferment_until", "Дата закінчення відстрочки"),
    ("military_rank", "Військове звання"),
    ("specialty", "Військово-облікова спеціальність"),
    ("authority", "ТЦК або інший орган обліку"),
    ("service", "Військова служба"),
];

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

/// SHA-256 у шістнадцятковому записі.
#[allow(clippy::needless_range_loop, clippy::chunks_exact_to_as_chunks)]
pub(crate) fn sha256(data: &[u8]) -> String {
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut message = data.to_vec();
    message.push(0x80);
    message.resize(message.len() + (64 + 55 - data.len() % 64) % 64, 0);
    message.extend(((data.len() as u64) * 8).to_be_bytes());
    for chunk in message.chunks_exact(64) {
        let mut w = [0u32; 64];
        for (i, word) in chunk.chunks_exact(4).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let choice = (e & f) ^ (!e & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(choice)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let majority = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(majority);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (slot, value) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *slot = slot.wrapping_add(value);
        }
    }
    h.iter().map(|word| format!("{word:08x}")).collect()
}

// ---------------------------------------------------------------- читання XLSX

struct Part {
    method: usize,
    packed: usize,
    size: usize,
    offset: usize,
}

fn le16(b: &[u8], at: usize) -> Option<usize> {
    let x = b.get(at..at + 2)?;
    Some(usize::from(u16::from_le_bytes([x[0], x[1]])))
}

fn le32(b: &[u8], at: usize) -> Option<usize> {
    let x = b.get(at..at + 4)?;
    Some(u32::from_le_bytes([x[0], x[1], x[2], x[3]]) as usize)
}

/// Частини архіву за центральним каталогом.
fn parts(b: &[u8]) -> Result<Vec<(String, Part)>> {
    let bad = || Error(BAD_BOOK.into());
    let last = b.len().saturating_sub(22);
    let first = last.saturating_sub(65535);
    let end = (first..=last)
        .rev()
        .find(|&i| b.get(i..i + 4) == Some(&b"PK\x05\x06"[..]))
        .ok_or_else(bad)?;
    let count = le16(b, end + 10).ok_or_else(bad)?;
    let mut at = le32(b, end + 16).ok_or_else(bad)?;
    let mut out = Vec::new();
    for _ in 0..count.min(2000) {
        if b.get(at..at + 4) != Some(&b"PK\x01\x02"[..]) {
            return Err(bad());
        }
        let name_len = le16(b, at + 28).ok_or_else(bad)?;
        let extra = le16(b, at + 30).ok_or_else(bad)?;
        let comment = le16(b, at + 32).ok_or_else(bad)?;
        let name = b.get(at + 46..at + 46 + name_len).ok_or_else(bad)?;
        out.push((
            String::from_utf8_lossy(name).into_owned(),
            Part {
                method: le16(b, at + 10).ok_or_else(bad)?,
                packed: le32(b, at + 20).ok_or_else(bad)?,
                size: le32(b, at + 24).ok_or_else(bad)?,
                offset: le32(b, at + 42).ok_or_else(bad)?,
            },
        ));
        at += 46 + name_len + extra + comment;
    }
    Ok(out)
}

fn unpack(b: &[u8], part: &Part) -> Result<Vec<u8>> {
    let bad = || Error(BAD_BOOK.into());
    if part.size > LIMIT {
        return Err(Error(TOO_BIG.into()));
    }
    let at = part.offset;
    if b.get(at..at + 4) != Some(&b"PK\x03\x04"[..]) {
        return Err(bad());
    }
    let name_len = le16(b, at + 26).ok_or_else(bad)?;
    let extra = le16(b, at + 28).ok_or_else(bad)?;
    let from = at + 30 + name_len + extra;
    let data = b.get(from..from + part.packed).ok_or_else(bad)?;
    match part.method {
        0 => Ok(data.to_vec()),
        8 => {
            let mut out = Vec::new();
            flate2::read::DeflateDecoder::new(data)
                .take(LIMIT as u64 + 1)
                .read_to_end(&mut out)
                .map_err(|_| bad())?;
            if out.len() > LIMIT {
                return Err(Error(TOO_BIG.into()));
            }
            Ok(out)
        }
        _ => Err(bad()),
    }
}

fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        let tail = &rest[i..];
        let known = tail.find(';').filter(|j| *j <= 10).and_then(|j| {
            let entity = &tail[1..j];
            let ch = match entity {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                _ => entity
                    .strip_prefix('#')
                    .and_then(|n| match n.strip_prefix(['x', 'X']) {
                        Some(hexa) => u32::from_str_radix(hexa, 16).ok(),
                        None => n.parse().ok(),
                    })
                    .and_then(char::from_u32),
            };
            ch.map(|ch| (ch, j))
        });
        match known {
            Some((ch, j)) => {
                out.push(ch);
                rest = &tail[j + 1..];
            }
            None => {
                out.push('&');
                rest = &tail[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Елементи `<name …>…</name>` і `<name …/>`: (атрибути, вміст). Вкладених однойменних
/// елементів у книзі немає.
fn elements<'a>(xml: &'a str, name: &str) -> Vec<(&'a str, &'a str)> {
    let open = format!("<{name}");
    let close = format!("</{name}>");
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(i) = rest.find(&open) {
        let after = &rest[i + open.len()..];
        let Some(first) = after.chars().next() else {
            break;
        };
        if !matches!(first, ' ' | '>' | '/' | '\t' | '\r' | '\n') {
            rest = after;
            continue;
        }
        let Some(end) = after.find('>') else {
            break;
        };
        let head = &after[..end];
        if let Some(attrs) = head.strip_suffix('/') {
            out.push((attrs, ""));
            rest = &after[end + 1..];
        } else {
            let body = &after[end + 1..];
            let Some(stop) = body.find(&close) else {
                break;
            };
            out.push((head, &body[..stop]));
            rest = &body[stop + close.len()..];
        }
    }
    out
}

fn attr<'a>(attrs: &'a str, name: &str) -> Option<&'a str> {
    let key = format!(" {name}=\"");
    let from = attrs.find(&key)? + key.len();
    let len = attrs[from..].find('"')?;
    Some(&attrs[from..from + len])
}

fn texts(xml: &str) -> String {
    elements(xml, "t")
        .iter()
        .map(|(_, body)| unescape(body))
        .collect()
}

/// Номер стовпця (з нуля) за посиланням на клітинку `AB12`.
fn column(cell: &str) -> usize {
    cell.bytes()
        .take_while(u8::is_ascii_alphabetic)
        .fold(0usize, |n, b| {
            n * 26 + usize::from(b.to_ascii_uppercase() - b'A') + 1
        })
        .saturating_sub(1)
}

fn cell_text(attrs: &str, inner: &str, shared: &[String]) -> String {
    let kind = attr(attrs, "t").unwrap_or("n");
    if kind == "inlineStr" {
        return texts(inner);
    }
    let value = elements(inner, "v")
        .first()
        .map_or("", |(_, body)| *body)
        .trim();
    if kind == "s" {
        return value
            .parse::<usize>()
            .ok()
            .and_then(|i| shared.get(i))
            .cloned()
            .unwrap_or_default();
    }
    unescape(value)
}

fn sheet_rows(xml: &str, shared: &[String]) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    for (_, row) in elements(xml, "row").into_iter().take(ROWS) {
        let mut cells: Vec<String> = Vec::new();
        for (attrs, inner) in elements(row, "c") {
            let at = attr(attrs, "r").map_or(cells.len(), column);
            if at > 1000 {
                continue;
            }
            if cells.len() <= at {
                cells.resize(at + 1, String::new());
            }
            cells[at] = cell_text(attrs, inner, shared);
        }
        rows.push(cells);
    }
    rows
}

/// Рядки першого аркуша книги XLSX як текст.
pub(crate) fn read_xlsx(bytes: &[u8]) -> Result<Vec<Vec<String>>> {
    let list = parts(bytes)?;
    let named = |name: &str| list.iter().find(|entry| entry.0 == name);
    let shared = match named("xl/sharedStrings.xml") {
        Some((_, part)) => {
            let xml = String::from_utf8_lossy(&unpack(bytes, part)?).into_owned();
            elements(&xml, "si")
                .iter()
                .map(|(_, body)| texts(body))
                .collect()
        }
        None => Vec::new(),
    };
    let sheet = named("xl/worksheets/sheet1.xml")
        .or_else(|| {
            list.iter()
                .filter(|entry| entry.0.starts_with("xl/worksheets/") && entry.0.ends_with(".xml"))
                .min_by(|a, b| a.0.cmp(&b.0))
        })
        .ok_or_else(|| Error(NO_SHEET.into()))?;
    let xml = String::from_utf8_lossy(&unpack(bytes, &sheet.1)?).into_owned();
    Ok(sheet_rows(&xml, &shared))
}

// ------------------------------------------------------------------ розбір форм

/// Заголовок без регістру, апострофів і ком: форми витягів пишуть їх по-різному.
fn norm(text: &str) -> String {
    text.to_lowercase()
        .replace(['’', 'ʼ', '\'', '`'], "")
        .replace(',', " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

const DETAILED: [&str; 6] = [
    "прізвище імя по батькові",
    "рнокпп",
    "дата народження",
    "ідентифікатор військовозобовязаного",
    "вид обліку особи",
    "статус обліку особи",
];

const SUMMARY: [&str; 8] = [
    "прізвище",
    "імя",
    "по батькові",
    "стать",
    "дата народження",
    "рнокпп",
    "статус",
    "примітка",
];

/// Заголовки детальної форми для полів профілю.
const DETAILED_FIELDS: [(&str, &str); 11] = [
    ("registry_id", "ідентифікатор військовозобовязаного"),
    ("account_type", "вид обліку особи"),
    ("account_status", "статус обліку особи"),
    ("reservist", "належність до резервістів"),
    ("booking", "бронювання"),
    ("booking_until", "дата кінця бронювання"),
    ("deferment_reason", "причина відстрочки"),
    ("deferment_until", "дата закінчення відстрочки"),
    ("military_rank", "військове звання"),
    ("specialty", "військово-облікова спеціальність"),
    ("service", "військова служба"),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Form {
    Detailed,
    Summary,
}

impl Form {
    fn name(self) -> &'static str {
        match self {
            Form::Detailed => "detailed",
            Form::Summary => "summary",
        }
    }
}

/// Один рядок витягу: ідентифікація особи й заповнені поля профілю.
struct Extract {
    row: usize,
    name: String,
    rnokpp: String,
    birth: String,
    fields: Vec<(&'static str, String)>,
}

fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// Дата як `РРРР-ММ-ДД`: з тексту `ДД.ММ.РРРР`, `РРРР-ММ-ДД` або з серійного числа Excel.
pub(crate) fn iso_date(text: &str) -> String {
    let t = text.trim();
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    let parts: Vec<&str> = t.get(..10).unwrap_or("").split(['.', '-']).collect();
    match parts[..] {
        [d, m, y]
            if t.len() >= 10
                && [d.len(), m.len(), y.len()] == [2, 2, 4]
                && digits(d)
                && digits(m)
                && digits(y)
                && t.as_bytes()[2] == b'.' =>
        {
            return format!("{y}-{m}-{d}");
        }
        [y, m, d]
            if t.len() >= 10
                && [d.len(), m.len(), y.len()] == [2, 2, 4]
                && digits(d)
                && digits(m)
                && digits(y)
                && t.as_bytes()[4] == b'-' =>
        {
            return format!("{y}-{m}-{d}");
        }
        _ => {}
    }
    let serial = t
        .parse::<f64>()
        .ok()
        .filter(|n| (1.0..100_000.0).contains(n));
    match serial {
        Some(n) => {
            let (y, m, d) = civil(n.floor() as i64 - 25_569);
            format!("{y:04}-{m:02}-{d:02}")
        }
        None => String::new(),
    }
}

/// РНОКПП: десять цифр; число з Excel може мати зайве `.0`.
fn tax_code(text: &str) -> String {
    let t = text.trim().trim_end_matches(".0");
    if t.len() == 10 && t.bytes().all(|b| b.is_ascii_digit()) {
        t.to_string()
    } else {
        String::new()
    }
}

/// Перша дата `ДД.ММ.РРРР` у примітці.
fn date_in(note: &str) -> String {
    note.split(|c: char| !(c.is_ascii_digit() || c == '.'))
        .map(iso_date)
        .find(|d| !d.is_empty())
        .unwrap_or_default()
}

fn header_map(row: &[String]) -> HashMap<String, usize> {
    let mut map = HashMap::new();
    for (i, cell) in row.iter().enumerate() {
        let key = norm(cell);
        if !key.is_empty() {
            map.entry(key).or_insert(i);
        }
    }
    map
}

fn find_form(rows: &[Vec<String>]) -> Option<(usize, Form, HashMap<String, usize>)> {
    for (i, row) in rows.iter().enumerate().take(20) {
        let map = header_map(row);
        if DETAILED.iter().all(|key| map.contains_key(*key)) {
            return Some((i, Form::Detailed, map));
        }
        if SUMMARY.iter().all(|key| map.contains_key(*key)) {
            return Some((i, Form::Summary, map));
        }
    }
    None
}

fn cell(map: &HashMap<String, usize>, row: &[String], key: &str) -> String {
    map.get(key)
        .and_then(|i| row.get(*i))
        .map(|t| t.trim().to_string())
        .unwrap_or_default()
}

fn detailed_row(map: &HashMap<String, usize>, row: &[String], at: usize) -> Extract {
    let mut fields: Vec<(&'static str, String)> = Vec::new();
    for (key, header) in DETAILED_FIELDS {
        let mut text = cell(map, row, header);
        if key.ends_with("_until") {
            text = iso_date(&text);
        }
        fields.push((key, text));
    }
    let authority = map
        .iter()
        .find(|(key, _)| key.starts_with("найменування тцк"))
        .and_then(|(_, i)| row.get(*i))
        .map(|t| t.trim().to_string())
        .unwrap_or_default();
    fields.push(("authority", authority));
    fields.retain(|(_, text)| !text.is_empty());
    Extract {
        row: at,
        name: cell(map, row, "прізвище імя по батькові"),
        rnokpp: tax_code(&cell(map, row, "рнокпп")),
        birth: iso_date(&cell(map, row, "дата народження")),
        fields,
    }
}

fn summary_row(map: &HashMap<String, usize>, row: &[String], at: usize) -> Extract {
    let name = ["прізвище", "імя", "по батькові"]
        .iter()
        .map(|key| cell(map, row, key))
        .filter(|t| !t.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let status = cell(map, row, "статус");
    let note = cell(map, row, "примітка");
    let lower = note.to_lowercase();
    let mut fields: Vec<(&'static str, String)> = Vec::new();
    if status.to_lowercase().starts_with("заброньовано") {
        fields.push(("booking_until", date_in(&note)));
    }
    fields.push(("booking", status));
    if lower.contains("відстроч") {
        fields.push(("deferment_reason", note.clone()));
    }
    if lower.contains("виключено з військового обліку") {
        fields.push(("account_status", "Виключено з військового обліку".into()));
    } else if lower.contains("не перебуває на військовому обліку") {
        fields.push(("account_status", "Не на обліку".into()));
    }
    fields.retain(|(_, text)| !text.is_empty());
    Extract {
        row: at,
        name,
        rnokpp: tax_code(&cell(map, row, "рнокпп")),
        birth: iso_date(&cell(map, row, "дата народження")),
        fields,
    }
}

fn parse_book(rows: &[Vec<String>]) -> Result<(Form, Vec<Extract>)> {
    let (head, form, map) = find_form(rows).ok_or_else(|| Error(NO_FORM.into()))?;
    let mut out = Vec::new();
    for (i, row) in rows.iter().enumerate().skip(head + 1) {
        if row.iter().all(|t| t.trim().is_empty()) {
            continue;
        }
        out.push(match form {
            Form::Detailed => detailed_row(&map, row, i + 1),
            Form::Summary => summary_row(&map, row, i + 1),
        });
    }
    Ok((form, out))
}

// ------------------------------------------------------------- особи й зіставлення

struct Person {
    id: Vec<u8>,
    name: String,
    rnokpp: String,
    birth: String,
}

fn plain(value: &Value) -> String {
    match value {
        Value::Text(t) => t.trim().to_string(),
        _ => String::new(),
    }
}

fn people(c: &Connection) -> Result<Vec<Person>> {
    let table = meta::table(c, "ФизическиеЛица", None)?.ok_or_else(|| Error(NO_PEOPLE.into()))?;
    let sql = format!(
        "SELECT {}, {}, {}, {}, {} FROM t{}",
        table.sql("ID"),
        table.sql("ФИО"),
        table.sql("Description"),
        table.sql("КодПоДРФО"),
        table.sql("ДатаРождения"),
        table.id
    );
    let mut statement = c.prepare(&sql)?;
    let rows = statement.query_map([], |r| {
        Ok([
            r.get::<_, Value>(0)?,
            r.get::<_, Value>(1)?,
            r.get::<_, Value>(2)?,
            r.get::<_, Value>(3)?,
            r.get::<_, Value>(4)?,
        ])
    })?;
    let mut out = Vec::new();
    for row in rows {
        let [id, full, short, code, birth] = row?;
        let Value::Blob(id) = id else { continue };
        let name = if plain(&full).is_empty() {
            plain(&short)
        } else {
            plain(&full)
        };
        out.push(Person {
            id,
            name,
            rnokpp: plain(&code),
            birth: plain(&birth).chars().take(10).collect(),
        });
    }
    Ok(out)
}

fn same_name(a: &str, b: &str) -> bool {
    norm(a) == norm(b)
}

enum Found<'a> {
    One(&'a Person),
    Many,
    Nobody,
    Conflict,
    NoKey,
}

fn find_person<'a>(people: &'a [Person], item: &Extract) -> Found<'a> {
    if !item.rnokpp.is_empty() {
        let by_code: Vec<&Person> = people.iter().filter(|p| p.rnokpp == item.rnokpp).collect();
        match by_code[..] {
            [one] => {
                let clash =
                    !item.birth.is_empty() && !one.birth.is_empty() && item.birth != one.birth;
                return if clash {
                    Found::Conflict
                } else {
                    Found::One(one)
                };
            }
            [] => {}
            _ => return Found::Many,
        }
    }
    if item.name.is_empty() || item.birth.is_empty() {
        return if item.rnokpp.is_empty() {
            Found::NoKey
        } else {
            Found::Nobody
        };
    }
    let by_name: Vec<&Person> = people
        .iter()
        .filter(|p| p.birth == item.birth && same_name(&p.name, &item.name))
        .collect();
    match by_name[..] {
        [one] => {
            let clash =
                !item.rnokpp.is_empty() && !one.rnokpp.is_empty() && one.rnokpp != item.rnokpp;
            if clash {
                Found::Conflict
            } else {
                Found::One(one)
            }
        }
        [] => Found::Nobody,
        _ => Found::Many,
    }
}

// --------------------------------------------------------------------- профіль

/// Зміна одного поля профілю, яку дав би витяг.
#[derive(Debug, Serialize)]
pub struct MilitaryChange {
    pub field: String,
    pub label: String,
    pub old: String,
    pub new: String,
    /// `add` — у профілі порожньо, `differs` — значення відрізняються, `same` — збігається.
    pub state: String,
}

#[derive(Debug, Serialize)]
pub struct MilitaryRow {
    pub row: usize,
    pub name: String,
    pub rnokpp: String,
    /// `match`, `nobody`, `many`, `conflict`, `nokey`.
    pub state: String,
    pub note: String,
    pub changes: Vec<MilitaryChange>,
}

#[derive(Debug, Serialize)]
pub struct MilitaryPreview {
    pub form: String,
    pub sha256: String,
    pub rows: Vec<MilitaryRow>,
    pub matched: usize,
    pub skipped: usize,
}

#[derive(Debug, Serialize)]
pub struct MilitaryApplied {
    pub import: i64,
    pub total: usize,
    pub matched: usize,
    pub updated: usize,
    pub skipped: Vec<Skipped>,
}

#[derive(Debug, Serialize)]
pub struct MilitaryImport {
    pub id: i64,
    pub file: String,
    pub sha256: String,
    pub imported: String,
    pub mode: String,
    pub total: i64,
    pub matched: i64,
    pub updated: i64,
    pub skipped: i64,
}

#[derive(Debug, Serialize)]
pub struct MilitaryProfile {
    pub person: String,
    pub name: String,
    pub fields: Vec<MilitaryChange>,
    pub checked: String,
    pub source: String,
}

struct Item {
    extract: Extract,
    state: &'static str,
    note: &'static str,
    person: Option<Vec<u8>>,
    changes: Vec<MilitaryChange>,
}

struct Plan {
    form: Form,
    sha256: String,
    items: Vec<Item>,
}

fn label(key: &str) -> &'static str {
    FIELDS
        .iter()
        .find(|(k, _)| *k == key)
        .map_or("", |(_, text)| *text)
}

fn current(c: &Connection, person: &[u8]) -> Result<Vec<String>> {
    let keys: Vec<&str> = FIELDS.iter().map(|(key, _)| *key).collect();
    let sql = format!(
        "SELECT {} FROM military_profile WHERE person = ?1",
        keys.join(", ")
    );
    let found = c
        .query_row(&sql, [person], |r| {
            (0..keys.len())
                .map(|i| r.get::<_, String>(i))
                .collect::<std::result::Result<Vec<_>, _>>()
        })
        .optional()?;
    Ok(found.unwrap_or_else(|| vec![String::new(); keys.len()]))
}

fn plan(c: &Connection, bytes: &[u8]) -> Result<Plan> {
    let (form, extracts) = parse_book(&read_xlsx(bytes)?)?;
    let people = people(c)?;
    let mut items = Vec::new();
    for extract in extracts {
        let (state, note, person) = match find_person(&people, &extract) {
            Found::One(p) => ("match", "", Some(p.id.clone())),
            Found::Many => ("many", MANY, None),
            Found::Nobody => ("nobody", NOBODY, None),
            Found::Conflict => ("conflict", CONFLICT, None),
            Found::NoKey => ("nokey", NO_KEY, None),
        };
        let mut changes = Vec::new();
        if let Some(id) = &person {
            let old = current(c, id)?;
            for (key, new) in &extract.fields {
                let at = FIELDS.iter().position(|(k, _)| k == key).unwrap_or(0);
                let before = old.get(at).cloned().unwrap_or_default();
                let state = if before.is_empty() {
                    "add"
                } else if before == *new {
                    "same"
                } else {
                    "differs"
                };
                changes.push(MilitaryChange {
                    field: (*key).to_string(),
                    label: label(key).to_string(),
                    old: before,
                    new: new.clone(),
                    state: state.to_string(),
                });
            }
        }
        items.push(Item {
            extract,
            state,
            note,
            person,
            changes,
        });
    }
    Ok(Plan {
        form,
        sha256: sha256(bytes),
        items,
    })
}

/// Що змінив би витяг; нічого не записує.
pub fn military_preview(c: &Connection, bytes: &[u8]) -> Result<MilitaryPreview> {
    let plan = plan(c, bytes)?;
    let matched = plan.items.iter().filter(|i| i.state == "match").count();
    let total = plan.items.len();
    let rows = plan
        .items
        .into_iter()
        .map(|item| MilitaryRow {
            row: item.extract.row,
            name: item.extract.name,
            rnokpp: item.extract.rnokpp,
            state: item.state.to_string(),
            note: item.note.to_string(),
            changes: item.changes,
        })
        .collect();
    Ok(MilitaryPreview {
        form: plan.form.name().to_string(),
        sha256: plan.sha256,
        rows,
        matched,
        skipped: total - matched,
    })
}

fn now(c: &Connection) -> Result<String> {
    Ok(c.query_row(
        "SELECT strftime('%Y-%m-%d %H:%M:%S', 'now', 'localtime')",
        [],
        |r| r.get(0),
    )?)
}

/// Застосовує витяг: `fill` доповнює порожні поля профілю, `update` ще й замінює відмінні.
/// Нових осіб не створює, порожні значення витягу нічого не стирають.
pub fn military_import(
    c: &Connection,
    file: &str,
    bytes: &[u8],
    mode: &str,
) -> Result<MilitaryApplied> {
    if mode != "fill" && mode != "update" {
        return Err(Error(BAD_MODE.into()));
    }
    let plan = plan(c, bytes)?;
    let total = plan.items.len();
    let stamp = now(c)?;
    let source = format!("{}:{file}", plan.form.name());
    let tx = c.unchecked_transaction()?;
    tx.execute(
        "INSERT INTO military_import (kind, file, sha256, imported, mode, total, matched, updated, skipped)
         VALUES (?1, ?2, ?3, ?4, ?5, 0, 0, 0, 0)",
        (plan.form.name(), file, &plan.sha256, &stamp, mode),
    )?;
    let import = tx.last_insert_rowid();
    let (mut matched, mut updated) = (0usize, 0usize);
    let mut skipped = Vec::new();
    for item in &plan.items {
        let Some(person) = &item.person else {
            skipped.push(Skipped {
                what: format!("{}: {}", item.extract.row, item.extract.name),
                why: item.note.to_string(),
            });
            continue;
        };
        matched += 1;
        tx.execute(
            "INSERT OR IGNORE INTO military_profile (person) VALUES (?1)",
            [person],
        )?;
        let mut written = false;
        for change in &item.changes {
            let write = change.state == "add" || (change.state == "differs" && mode == "update");
            if write {
                // назви колонок беруться лише зі сталого переліку FIELDS
                let sql = format!(
                    "UPDATE military_profile SET {} = ?1 WHERE person = ?2",
                    change.field
                );
                tx.execute(&sql, (&change.new, person))?;
                written = true;
            }
        }
        if written {
            updated += 1;
        }
        // «Джерело» й «Перевірено» переходять на цей витяг лише тоді, коли профіль із ним
        // не розходиться: інакше стара дата чи звання виглядали б узятими з нового файла.
        let kept_old = mode == "fill" && item.changes.iter().any(|ch| ch.state == "differs");
        if !kept_old {
            tx.execute(
                "UPDATE military_profile SET source = ?1, checked = ?2 WHERE person = ?3",
                (&source, &stamp, person),
            )?;
        }
        let snapshot: BTreeMap<&str, &str> = item
            .extract
            .fields
            .iter()
            .map(|(key, text)| (*key, text.as_str()))
            .collect();
        let snapshot = serde_json::to_string(&snapshot).map_err(|_| Error(NO_SNAPSHOT.into()))?;
        tx.execute(
            "INSERT OR IGNORE INTO military_history (person, import_id, row_no, fingerprint, snapshot, imported)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            (
                person,
                import,
                item.extract.row as i64,
                sha256(snapshot.as_bytes()),
                &snapshot,
                &stamp,
            ),
        )?;
    }
    tx.execute(
        "UPDATE military_import SET total = ?1, matched = ?2, updated = ?3, skipped = ?4 WHERE id = ?5",
        (total as i64, matched as i64, updated as i64, skipped.len() as i64, import),
    )?;
    tx.commit()?;
    Ok(MilitaryApplied {
        import,
        total,
        matched,
        updated,
        skipped,
    })
}

/// Журнал імпортів, новіші першими.
pub fn military_imports(c: &Connection) -> Result<Vec<MilitaryImport>> {
    let mut statement = c.prepare(
        "SELECT id, file, sha256, imported, mode, total, matched, updated, skipped
         FROM military_import ORDER BY id DESC",
    )?;
    let rows = statement.query_map([], |r| {
        Ok(MilitaryImport {
            id: r.get(0)?,
            file: r.get(1)?,
            sha256: r.get(2)?,
            imported: r.get(3)?,
            mode: r.get(4)?,
            total: r.get(5)?,
            matched: r.get(6)?,
            updated: r.get(7)?,
            skipped: r.get(8)?,
        })
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

/// Профілі осіб із заповненими полями.
pub fn military_profiles(c: &Connection) -> Result<Vec<MilitaryProfile>> {
    let names: HashMap<Vec<u8>, String> = people(c)
        .map(|list| list.into_iter().map(|p| (p.id, p.name)).collect())
        .unwrap_or_default();
    let keys: Vec<&str> = FIELDS.iter().map(|(key, _)| *key).collect();
    let sql = format!(
        "SELECT person, source, checked, {} FROM military_profile ORDER BY checked DESC",
        keys.join(", ")
    );
    let mut statement = c.prepare(&sql)?;
    let rows = statement.query_map([], |r| {
        let person: Vec<u8> = r.get(0)?;
        let source: String = r.get(1)?;
        let checked: String = r.get(2)?;
        let mut values = Vec::new();
        for i in 0..keys.len() {
            values.push(r.get::<_, String>(i + 3)?);
        }
        Ok((person, source, checked, values))
    })?;
    let mut out = Vec::new();
    for row in rows {
        let (person, source, checked, values) = row?;
        let fields = FIELDS
            .iter()
            .zip(values)
            .filter(|(_, text)| !text.is_empty())
            .map(|((key, name), text)| MilitaryChange {
                field: (*key).to_string(),
                label: (*name).to_string(),
                old: String::new(),
                new: text,
                state: "same".to_string(),
            })
            .collect();
        out.push(MilitaryProfile {
            name: names.get(&person).cloned().unwrap_or_default(),
            person: hex(&person),
            fields,
            checked,
            source,
        });
    }
    Ok(out)
}
