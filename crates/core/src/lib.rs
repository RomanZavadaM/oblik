//! Ядро обліку: рахунки, проводки та запити до них. Вікна лише показують готовий результат.
mod balance;
mod browse;
mod card;
#[cfg(test)]
mod tests;

pub use balance::{period_of_data, trial_balance, Balance, BalanceRow, Sums};
pub use browse::{table_rows, tables, Page, TableInfo};
pub use card::{account_card, Card, CardRow};

use oblik_storage::rusqlite::{types::ValueRef, Connection, OptionalExtension};
use oblik_storage::{Error, Result};

/// Рядків на одній сторінці перегляду.
pub const PAGE: usize = 200;

/// Копійки у вигляді `1 234 567,89`; нуль не показується.
pub fn money(kopecks: i64) -> String {
    if kopecks == 0 {
        return String::new();
    }
    scaled(kopecks, 2)
}

/// Ціле з `scale` знаками після коми, з поділом на тисячі.
pub fn scaled(value: i64, scale: u32) -> String {
    let abs = value.unsigned_abs();
    let unit = 10u64.pow(scale);
    let whole = (abs / unit).to_string();
    let mut out = String::from(if value < 0 { "-" } else { "" });
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i).is_multiple_of(3) {
            out.push('\u{a0}');
        }
        out.push(c);
    }
    if scale > 0 {
        out.push_str(&format!(",{:0width$}", abs % unit, width = scale as usize));
    }
    out
}

/// `РРРР-ММ-ДД[ ГГ:ХХ:СС]` → `ДД.ММ.РРРР`; час опускається, якщо це північ.
pub fn date_ua(date: &str) -> String {
    match (date.get(0..4), date.get(5..7), date.get(8..10)) {
        (Some(y), Some(m), Some(d)) if date.as_bytes()[4] == b'-' => {
            let time = date
                .get(10..)
                .filter(|t| *t != " 00:00:00")
                .unwrap_or_default();
            format!("{d}.{m}.{y}{time}")
        }
        _ => date.to_string(),
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(text: &str) -> Result<Vec<u8>> {
    let bad = || Error("Неправильний ідентифікатор.".into());
    if !text.len().is_multiple_of(2) || !text.is_ascii() {
        return Err(bad());
    }
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).map_err(|_| bad()))
        .collect()
}

/// Подання посилання; невідоме показується скороченим ідентифікатором.
fn presentation(c: &Connection, id: &[u8]) -> Result<String> {
    let found: Option<String> = c
        .prepare_cached("SELECT text FROM ref WHERE id = ?1")?
        .query_row([id], |r| r.get(0))
        .optional()?;
    Ok(found.unwrap_or_else(|| format!("‹{}›", hex(&id[..id.len().min(4)]))))
}

/// Значення складеного типу як текст.
fn shown(c: &Connection, value: ValueRef) -> Result<String> {
    Ok(match value {
        ValueRef::Null => String::new(),
        ValueRef::Blob(id) => presentation(c, id)?,
        ValueRef::Integer(i) => i.to_string(),
        ValueRef::Real(f) => f.to_string(),
        ValueRef::Text(t) => String::from_utf8_lossy(t).into_owned(),
    })
}

fn check_date(date: &str) -> Result<()> {
    let ok = date.len() == 10
        && date
            .bytes()
            .enumerate()
            .all(|(i, b)| matches!(i, 4 | 7) == (b == b'-') && (b == b'-' || b.is_ascii_digit()));
    if ok {
        Ok(())
    } else {
        Err(Error("Вкажіть дати періоду.".into()))
    }
}
