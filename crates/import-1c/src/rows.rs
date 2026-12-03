//! Перетворення рядка вивантаження на значення колонок.
use crate::events::{broken, Item, Node};
use crate::schema::{Field, Table};
use std::io;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Ref,
    Num,
    Date,
    Str,
    Bool,
    /// Складений тип: посилання, число, рядок тощо.
    Any,
}

impl Kind {
    pub fn code(self) -> &'static str {
        match self {
            Kind::Ref => "ref",
            Kind::Num => "num",
            Kind::Date => "date",
            Kind::Str => "str",
            Kind::Bool => "bool",
            Kind::Any => "any",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Cell {
    Empty,
    Ref([u8; 16]),
    /// Ціле, помножене на 10^scale.
    Num(i64),
    Text(String),
    Bool(bool),
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Part {
    Single,
    TypeMark,
    Of(u8),
    TableNumber,
}

pub struct Column {
    pub field: String,
    /// `None`: колонка потрібна лише для читання (двійкові дані, версія).
    pub kind: Option<Kind>,
    pub scale: u32,
    parts: Vec<Part>,
    code: u8,
}

impl Column {
    /// Колонка, значення якої вже розібрані.
    pub fn new(field: &str, kind: Option<Kind>, scale: u32) -> Column {
        Column {
            field: field.to_string(),
            kind,
            scale,
            parts: Vec::new(),
            code: 0,
        }
    }
}

fn column(f: &Field) -> Option<Column> {
    // версія не зберігається у вивантаженні
    if f.types.len() == 1 && f.types[0].code == b'V' {
        return None;
    }
    let has = |c: u8| f.types.iter().any(|t| t.code == c);
    let refs: Vec<_> = f.types.iter().filter(|t| t.code == b'R').collect();
    let one_table = refs.len() == 1 && refs[0].target.is_some();
    let scale = f
        .types
        .iter()
        .find(|t| t.code == b'N')
        .map_or(0, |t| t.precision);
    let (parts, kind, code) = if f.types.len() == 1 {
        let code = f.types[0].code;
        if code == b'R' && !one_table {
            (
                vec![Part::TableNumber, Part::Of(b'R')],
                Some(Kind::Ref),
                code,
            )
        } else {
            let kind = match code {
                b'R' => Some(Kind::Ref),
                b'N' => Some(Kind::Num),
                b'T' => Some(Kind::Date),
                b'S' => Some(Kind::Str),
                b'L' => Some(Kind::Bool),
                _ => None,
            };
            (vec![Part::Single], kind, code)
        }
    } else {
        let mut parts = vec![Part::TypeMark];
        parts.extend(b"LNTSB".iter().filter(|c| has(**c)).map(|c| Part::Of(*c)));
        if !refs.is_empty() {
            if !one_table {
                parts.push(Part::TableNumber);
            }
            parts.push(Part::Of(b'R'));
        }
        (parts, Some(Kind::Any), 0)
    };
    Some(Column {
        field: f.name.clone(),
        kind,
        scale,
        parts,
        code,
    })
}

/// Колонки таблиці в порядку значень у рядку.
pub fn columns(t: &Table) -> Vec<Column> {
    let mut out = Vec::new();
    if t.parent.is_some() {
        let separator = t.separated.then_some(("_Sep", None));
        let prefix = [
            Some(("_Owner", Some(Kind::Ref))),
            separator,
            Some(("_Key", None)),
        ];
        for (name, kind) in prefix.into_iter().flatten() {
            out.push(Column {
                field: name.to_string(),
                kind,
                scale: 0,
                parts: vec![Part::Single],
                code: b'R',
            });
        }
    }
    out.extend(t.fields.iter().filter_map(column));
    out
}

/// Дробовий рядок у ціле з `scale` знаками після коми.
pub fn scaled(text: &str, scale: u32) -> Option<i64> {
    let (sign, digits) = match text.strip_prefix('-') {
        Some(rest) => (-1, rest),
        None => (1, text),
    };
    let (whole, frac) = digits.split_once('.').unwrap_or((digits, ""));
    let frac = frac.trim_end_matches('0');
    if frac.len() > scale as usize || !digits.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
        return None;
    }
    let mut value: i64 = if whole.is_empty() {
        0
    } else {
        whole.parse().ok()?
    };
    let mut frac = frac.bytes();
    for _ in 0..scale {
        let d = frac.next().map_or(0, |b| i64::from(b - b'0'));
        value = value.checked_mul(10)?.checked_add(d)?;
    }
    Some(sign * value)
}

/// 1/10000 с від 01.01.0001 → `РРРР-ММ-ДД ГГ:ХХ:СС`; порожня дата → `None`.
pub fn date(ticks: u64) -> Option<String> {
    let seconds = (ticks / 10_000) as i64;
    let days = seconds / 86_400;
    if days == 0 {
        return None;
    }
    // алгоритм «days → civil», відлік від 01.03.0000
    let z = days + 306;
    let era = z / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    let s = seconds % 86_400;
    Some(format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02}",
        s / 3600,
        s / 60 % 60,
        s % 60
    ))
}

/// Значення рядка: прості або (для довгих значень) список шматків.
fn joined(n: &Node) -> Option<Item> {
    match n {
        Node::Item(i) => Some(i.clone()),
        Node::List(l) => {
            let mut text = String::new();
            for part in l {
                text.push_str(&joined(part)?.text().unwrap_or_default());
            }
            Some(Item::Text(text))
        }
    }
}

fn value(item: &Item, code: u8, scale: u32) -> io::Result<Cell> {
    Ok(match (code, item) {
        (b'R', Item::Uuid(u)) if *u != [0; 16] => Cell::Ref(*u),
        (b'R', _) => Cell::Empty,
        (b'L', Item::Int(v)) => Cell::Bool(*v != 0),
        (b'N', Item::Int(v)) => Cell::Num(
            v.checked_mul(10i64.pow(scale))
                .ok_or_else(|| broken("завелике число"))?,
        ),
        (b'N', Item::Number(s)) => {
            Cell::Num(scaled(s, scale).ok_or_else(|| broken("нерозпізнане число"))?)
        }
        (b'T', Item::Date(t)) => date(*t).map_or(Cell::Empty, Cell::Text),
        (b'T', _) => Cell::Empty,
        // рядок з одного символу записаний його кодом, порожній — нулем
        (b'S', Item::Int(v)) => match u32::try_from(*v).ok().and_then(char::from_u32) {
            Some('\0') | None => Cell::Empty,
            Some(c) => Cell::Text(c.to_string()),
        },
        (b'S', other) => other.text().map_or(Cell::Empty, Cell::Text),
        _ => Cell::Empty,
    })
}

/// Значення в колонці складеного типу.
fn any_value(code: u8, item: &Item) -> Cell {
    match (code, item) {
        (b'R', Item::Uuid(u)) if *u != [0; 16] => Cell::Ref(*u),
        (b'N', Item::Int(v)) => Cell::Text(v.to_string()),
        (b'N', Item::Number(s)) => Cell::Text(s.clone()),
        (b'T', Item::Date(t)) => date(*t).map_or(Cell::Empty, Cell::Text),
        (b'L', Item::Int(v)) => Cell::Bool(*v != 0),
        (b'S', Item::Int(v)) => u32::try_from(*v)
            .ok()
            .and_then(char::from_u32)
            .filter(|c| *c != '\0')
            .map_or(Cell::Empty, |c| Cell::Text(c.to_string())),
        (b'S', other) => other.text().map_or(Cell::Empty, Cell::Text),
        _ => Cell::Empty,
    }
}

/// Код типу за ознакою складеного значення (1С: 2 булеве, 3 число, 4 дата, 5 рядок, 8 посилання).
fn marked(item: &Item) -> u8 {
    let n = match item {
        Item::Int(v) => *v,
        Item::Bytes(b) => b.first().map_or(0, |b| i64::from(*b)),
        _ => 0,
    };
    match n {
        2 => b'L',
        3 => b'N',
        4 => b'T',
        5 => b'S',
        8 => b'R',
        _ => b'E',
    }
}

/// Розбирає рядок: кожна колонка — ознака 0 (NULL) або 1 і значення.
pub fn decode(columns: &[Column], row: &[Node]) -> io::Result<Vec<Cell>> {
    let mut at = 0;
    let mut next = || {
        let n = row.get(at).ok_or_else(|| broken("короткий рядок таблиці"));
        at += 1;
        n
    };
    let mut out = Vec::with_capacity(columns.len());
    for c in columns {
        let mut cell = Cell::Empty;
        let mut mark = None;
        for part in &c.parts {
            if matches!(next()?.item(), Some(Item::Int(0))) {
                continue;
            }
            let raw = next()?;
            let Some(kind) = c.kind else { continue };
            let item = joined(raw).ok_or_else(|| broken("порожнє значення"))?;
            match part {
                Part::Single if kind == Kind::Any => {}
                Part::Single => cell = value(&item, c.code, c.scale)?,
                Part::TableNumber => {}
                Part::TypeMark => mark = Some(marked(&item)),
                Part::Of(code) if kind == Kind::Any => {
                    if mark == Some(*code) {
                        cell = any_value(*code, &item);
                    }
                }
                Part::Of(code) => cell = value(&item, *code, c.scale)?,
            }
        }
        out.push(cell);
    }
    if at != row.len() {
        return Err(broken("зайві значення в рядку таблиці"));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_keep_every_kopeck() {
        assert_eq!(scaled("-4952.1", 2), Some(-495_210));
        assert_eq!(scaled("0.005", 3), Some(5));
        assert_eq!(scaled("12", 2), Some(1200));
        assert_eq!(scaled(".5", 2), Some(50));
        assert_eq!(scaled("1.234", 2), None);
        assert_eq!(scaled("1e5", 2), None);
    }

    #[test]
    fn dates() {
        // 738_156 днів від 01.01.0001 = 01.01.2022
        let ticks = |days: u64, s: u64| (days * 86_400 + s) * 10_000;
        assert_eq!(
            date(ticks(738_155, 3661)).as_deref(),
            Some("2022-01-01 01:01:01")
        );
        assert_eq!(date(ticks(59, 0)).as_deref(), Some("0001-03-01 00:00:00"));
        assert_eq!(date(0), None);
    }
}
