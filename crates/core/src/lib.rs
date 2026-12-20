//! Ядро обліку: рахунки, проводки та запити до них. Вікна лише показують готовий результат.
mod analytics;
mod archive;
mod balance;
mod browse;
mod calendar;
mod card;
mod cash;
mod document;
mod esv_review;
mod esv_xml;
mod generic_form;
mod goods;
mod hire;
mod input;
mod links;
mod logo;
mod meta;
mod military;
mod moves;
mod orders;
mod orders_load;
mod pit_review;
mod policy;
mod presets;
mod print;
mod reconcile;
mod report_schema;
mod salary;
mod salary_calc;
mod sections;
mod sheet;
mod stock;
pub(crate) mod surcharge;
#[cfg(test)]
mod tests;
mod timesheet;
mod transfer;
mod xlsx;
mod xsd_regex;

pub use analytics::{
    analytics, analytics_for, analytics_kinds, analytics_kinds_for, Analytics, Kind,
};
pub use archive::{
    archive_register, archive_remove, archive_rows, archive_save, report_archive, ArchiveCopy,
    ArchiveItem,
};
pub use balance::{
    closing_review, ledger_companies, period_of_data, trial_balance, trial_balance_for, Balance,
    BalanceRow, ClosingRow, Sums,
};
pub use browse::{
    document_counts, register_slice, table_groups, table_rows, tables, Filter, Groups, Page, Slice,
    TableInfo,
};
pub use card::{account_balance, account_turnovers, AccountBalance, Turnover};
pub use card::{
    account_card, account_card_for, journal, journal_correspondence, journal_csv, journal_groups,
    journal_problems, Card, CardRow, Correspondence, Journal, JournalFilter, JournalGroup, Link,
    Only,
};
pub use cash::{
    cash_currencies, cash_days, cash_forms, cash_organizations, cash_report, check_orders, CashDay,
    CashForms, CashLine, CashOptions, OrderCheck, OrderFinding,
};
pub use document::{document, Document, Section};
pub use esv_review::{esv_people, esv_review, EsvPeople, EsvPerson, EsvReview};
pub use esv_xml::{esv_xml, XmlFile};
pub use generic_form::{
    blank as blank_entry, blank_row, check as check_entry, delete_draft, doc_spec, doc_specs,
    list_drafts, load_draft, save_draft, DocSpec, Draft, DraftInfo, Entry, FieldSpec, FieldType,
    PartSpec, Problem,
};
pub use goods::{Goods, Row};
pub use input::{
    blank, delete, draft, form_data, forms, lock, own, preview, salary_count, save, save_checked,
    set_lock, sheet_count, unpaid_sheets, values, Choice, Dim, Form, FormData, Input, Line, Scheme,
    Side,
};
pub use links::{usage_entries, usage_rows, usages, Usage, Usages};
pub use logo::{logo, logo_set};
pub use military::{
    military_import, military_imports, military_preview, military_profiles, MilitaryApplied,
    MilitaryChange, MilitaryImport, MilitaryPreview, MilitaryProfile, MilitaryRow,
};
pub use orders::{
    order, order_choices, order_delete, order_number, order_people, order_renew, order_save,
    orders, Order, OrderChoices, OrderItem, OrderList, OrderRow, Person,
};
pub use orders_load::{orders_load, Loaded};
pub use pit_review::{pit_people, PitPeople, PitPerson};
pub use policy::{
    policy, policy_applied, policy_delete, policy_save, policy_sections, Applied, Policy,
    PolicyChange, PolicyField, PolicyRow, PolicySection,
};
pub use presets::{report_presets, PresetChange};
pub use print::{print, print_forms, reset_print, save_print, PrintForm, Printed};
pub use reconcile::{
    reconcile, reconcile_form, reconcile_parties, ReconcileParty, ReconcileRow, Reconciliation,
};
pub use report_schema::{decode_cp1251, parse_schema, parse_xml, Node, Schema};
pub use salary::{Accrual, Deduction, EsvRow, Pit, Salary};
pub use sections::{sections, AppSection, Group};
pub use sheet::{PayFund, PayRow, PayTax, Payout, Sheet, Unpaid};
pub use stock::{stock, Stock, StockRow};
pub use timesheet::{
    leave_delete, leave_save, leaves, regime_delete, regime_save, regimes, timesheet,
    timesheet_fill, timesheet_mark, Absence, Leave, Mark, Regime, TimeCell, TimeCode, TimeRow,
    Timesheet,
};
pub use transfer::{transfer, Skipped, Transfer};
pub use xlsx::{
    closing_xlsx, esv_people_xlsx, esv_xlsx, pit_people_xlsx, reconcile_xlsx, register_xlsx,
    stock_xlsx, time_xlsx, turnover_xlsx,
};

use oblik_storage::rusqlite::{types::Value, types::ValueRef, Connection, OptionalExtension};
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

/// Значення бази як рядок, щоб вікно могло повернути його для відбору.
fn key(value: ValueRef) -> String {
    match value {
        ValueRef::Null => "n".into(),
        ValueRef::Integer(i) => format!("i{i}"),
        ValueRef::Real(f) => format!("f{f}"),
        ValueRef::Text(t) => format!("t{}", String::from_utf8_lossy(t)),
        ValueRef::Blob(b) => format!("b{}", hex(b)),
    }
}

fn unkey(key: &str) -> Result<Value> {
    let bad = || Error("Неправильний ключ відбору.".into());
    let mut chars = key.chars();
    let kind = chars.next().ok_or_else(bad)?;
    let rest = chars.as_str();
    Ok(match kind {
        'n' => Value::Null,
        'i' => Value::Integer(rest.parse().map_err(|_| bad())?),
        'f' => Value::Real(rest.parse().map_err(|_| bad())?),
        't' => Value::Text(rest.into()),
        'b' => Value::Blob(unhex(rest)?),
        _ => return Err(bad()),
    })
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
