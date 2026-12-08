//! Касова книга (КО-4) та журнал реєстрації касових ордерів (КО-3) за проводками рахунку
//! готівки. Аркуш — один на кожен день із рухом; нумерація починається з нового року.
use crate::{date_ua, meta, money, presentation};
use oblik_storage::rusqlite::{types::Value, Connection, OptionalExtension};
use oblik_storage::{Error, Result};
use serde::Serialize;
use std::collections::BTreeMap;

const RECEIPT: &str = "ПриходныйКассовыйОрдер";
const EXPENSE: &str = "РасходныйКассовыйОрдер";

#[derive(Debug, Serialize, PartialEq)]
pub struct CashLine {
    /// Номер касового ордера (або назва документа, якщо це не ордер).
    pub number: String,
    /// Від кого отримано чи кому видано.
    pub party: String,
    /// Кореспондуючі рахунки.
    pub accounts: String,
    pub income: i64,
    pub expense: i64,
}

#[derive(Debug, Serialize)]
pub struct CashDay {
    pub date: String,
    /// Номер аркуша з початку року.
    pub sheet: usize,
    pub opening: i64,
    pub lines: Vec<CashLine>,
    pub income: i64,
    pub expense: i64,
    pub closing: i64,
}

/// Готові до друку форми за період.
#[derive(Debug, Serialize)]
pub struct CashForms {
    pub book: String,
    pub journal: String,
    pub days: usize,
}

fn cash_accounts(c: &Connection) -> Result<Vec<Vec<u8>>> {
    // національна валюта; якщо субрахунків немає — увесь рахунок 30
    for pattern in ["301%", "30%"] {
        let found: Vec<Vec<u8>> = c
            .prepare("SELECT id FROM account WHERE code LIKE ?1")?
            .query_map([pattern], |r| r.get(0))?
            .collect::<std::result::Result<_, _>>()?;
        if !found.is_empty() {
            return Ok(found);
        }
    }
    Err(Error("У плані рахунків немає рахунку готівки.".into()))
}

fn code(c: &Connection, account: &[u8]) -> Result<String> {
    Ok(c.prepare_cached("SELECT code FROM account WHERE id = ?1")?
        .query_row([account], |r| r.get(0))
        .optional()?
        .unwrap_or_default())
}

/// Номер ордера та контрагент (або вільний текст) з шапки документа.
fn header(c: &Connection, document: &[u8], incoming: bool) -> Result<(String, String)> {
    let (kind, person) = if incoming {
        (RECEIPT, "ПринятоОт")
    } else {
        (EXPENSE, "Выдать")
    };
    if let Some(table) = meta::table(c, kind, None)? {
        let id = Value::Blob(document.to_vec());
        if let Some(row) = table.rows(c, "ID", &id)?.pop() {
            let line = |name: &str| match row.get(name) {
                Some(Value::Text(t)) => t.trim().to_string(),
                _ => String::new(),
            };
            let mut number = line("НомерОрдера");
            if number.is_empty() {
                number = line("Number");
            }
            let mut party = line(person);
            if party.is_empty() {
                if let Some(Value::Blob(b)) = row.get("Контрагент") {
                    party = presentation(c, b)?;
                }
            }
            return Ok((number, party));
        }
    }
    Ok((presentation(c, document)?, String::new()))
}

/// Дні з рухом готівки за період, із залишками та номерами аркушів.
pub fn cash_days(c: &Connection, from: &str, to: &str) -> Result<Vec<CashDay>> {
    let accounts = cash_accounts(c)?;
    let is_cash = |a: &Option<Vec<u8>>| a.as_ref().is_some_and(|a| accounts.contains(a));
    let mut query = c.prepare(
        "SELECT substr(period, 1, 10), doc, dt, ct, amount FROM entry
         WHERE active = 1 AND substr(period, 1, 10) <= ?1 ORDER BY period, rowid",
    )?;
    let mut rows = query.query([to])?;
    let mut balance = 0i64;
    let mut year = String::new();
    let mut sheet = 0usize;
    let mut last = String::new();
    let mut days: BTreeMap<String, CashDay> = BTreeMap::new();
    // порядок документів у дні та чи це прихід
    let mut places: BTreeMap<(String, Vec<u8>, bool), usize> = BTreeMap::new();
    while let Some(r) = rows.next()? {
        let date: String = r.get(0)?;
        let document: Option<Vec<u8>> = r.get(1)?;
        let dt: Option<Vec<u8>> = r.get(2)?;
        let ct: Option<Vec<u8>> = r.get(3)?;
        let amount: i64 = r.get(4)?;
        let (incoming, outgoing) = (is_cash(&dt), is_cash(&ct));
        // переміщення між касовими субрахунками залишок не міняє
        if incoming == outgoing {
            continue;
        }
        if date != last {
            if date.get(..4) != Some(year.as_str()) {
                year = date.get(..4).unwrap_or_default().to_string();
                sheet = 0;
            }
            sheet += 1;
            last = date.clone();
        }
        let signed = if incoming { amount } else { -amount };
        if date.as_str() >= from {
            let day = days.entry(date.clone()).or_insert_with(|| CashDay {
                date: date.clone(),
                sheet,
                opening: balance,
                lines: Vec::new(),
                income: 0,
                expense: 0,
                closing: balance,
            });
            let document = document.unwrap_or_default();
            let key = (date.clone(), document.clone(), incoming);
            let at = match places.get(&key) {
                Some(at) => *at,
                None => {
                    let (number, party) = header(c, &document, incoming)?;
                    day.lines.push(CashLine {
                        number,
                        party,
                        accounts: String::new(),
                        income: 0,
                        expense: 0,
                    });
                    places.insert(key, day.lines.len() - 1);
                    day.lines.len() - 1
                }
            };
            let other = if incoming { &ct } else { &dt };
            let other = code(c, other.as_deref().unwrap_or_default())?;
            let line = &mut day.lines[at];
            if !other.is_empty() && !line.accounts.split(", ").any(|a| a == other) {
                if !line.accounts.is_empty() {
                    line.accounts.push_str(", ");
                }
                line.accounts.push_str(&other);
            }
            if incoming {
                line.income += amount;
                day.income += amount;
            } else {
                line.expense += amount;
                day.expense += amount;
            }
            day.closing += signed;
        }
        balance += signed;
    }
    Ok(days.into_values().collect())
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Сума в друкованій формі: нуль показується прочерком.
fn cell(kopecks: i64) -> String {
    if kopecks == 0 {
        "—".to_string()
    } else {
        money(kopecks)
    }
}

fn organization(c: &Connection) -> Result<String> {
    Ok(match crate::orders::organization(c)? {
        Some(id) => presentation(c, &id)?,
        None => String::new(),
    })
}

fn book(org: &str, days: &[CashDay]) -> String {
    let mut out = String::from("<style>@page { size: A4; margin: 12mm; }</style>");
    for (i, day) in days.iter().enumerate() {
        let orders_in = day.lines.iter().filter(|l| l.income != 0).count();
        let orders_out = day.lines.iter().filter(|l| l.expense != 0).count();
        let break_before = if i == 0 {
            ""
        } else {
            " style=\"page-break-before: always\""
        };
        out.push_str(&format!(
            "<div{break_before}><p class=\"note\">Типова форма № КО-4</p><p><b>{}</b></p>\
             <h2>Касова книга за {} — аркуш {}</h2><table class=\"grid\"><thead><tr>\
             <th>Номер документа</th><th>Від кого отримано чи кому видано</th>\
             <th>Кореспондуючий рахунок</th><th>Надходження</th><th>Видаток</th></tr></thead>\
             <tr><td colspan=\"3\"><b>Залишок на початок дня</b></td>\
             <td class=\"num\"><b>{}</b></td><td></td></tr>",
            escape(org),
            date_ua(&day.date),
            day.sheet,
            cell(day.opening)
        ));
        for line in &day.lines {
            out.push_str(&format!(
                "<tr><td class=\"center\">{}</td><td>{}</td><td class=\"center\">{}</td>\
                 <td class=\"num\">{}</td><td class=\"num\">{}</td></tr>",
                escape(&line.number),
                escape(&line.party),
                escape(&line.accounts),
                cell(line.income),
                cell(line.expense)
            ));
        }
        out.push_str(&format!(
            "<tr><td colspan=\"3\"><b>Разом за день</b></td><td class=\"num\"><b>{}</b></td>\
             <td class=\"num\"><b>{}</b></td></tr>\
             <tr><td colspan=\"3\"><b>Залишок на кінець дня</b></td>\
             <td class=\"num\"><b>{}</b></td><td></td></tr></table>\
             <p>Прибуткових ордерів: {orders_in}, видаткових: {orders_out}.</p>\
             <p class=\"sign\">Касир <span class=\"line\"></span></p>\
             <p class=\"sign\">Бухгалтер <span class=\"line\"></span></p></div>",
            cell(day.income),
            cell(day.expense),
            cell(day.closing)
        ));
    }
    out
}

fn journal(org: &str, from: &str, to: &str, days: &[CashDay]) -> String {
    let mut out = format!(
        "<style>@page {{ size: A4; margin: 12mm; }}</style>\
         <p class=\"note\">Типова форма № КО-3</p><p><b>{}</b></p>\
         <h2>Журнал реєстрації прибуткових і видаткових касових документів<br>\
         <small>з {} по {}</small></h2>",
        escape(org),
        date_ua(from),
        date_ua(to)
    );
    for (title, incoming) in [("Прибуткові", true), ("Видаткові", false)] {
        out.push_str(&format!(
            "<h3>{title}</h3><table class=\"grid\"><thead><tr><th>Дата</th><th>Номер</th>\
             <th>Сума</th><th>Від кого чи кому</th></tr></thead>"
        ));
        let mut total = 0;
        for day in days {
            for line in &day.lines {
                let amount = if incoming { line.income } else { line.expense };
                if amount == 0 {
                    continue;
                }
                total += amount;
                out.push_str(&format!(
                    "<tr><td class=\"center\">{}</td><td class=\"center\">{}</td>\
                     <td class=\"num\">{}</td><td>{}</td></tr>",
                    date_ua(&day.date),
                    escape(&line.number),
                    money(amount),
                    escape(&line.party)
                ));
            }
        }
        out.push_str(&format!(
            "<tr><td colspan=\"2\"><b>Разом</b></td><td class=\"num\"><b>{}</b></td><td></td></tr></table>",
            cell(total)
        ));
    }
    out
}

pub fn cash_forms(c: &Connection, from: &str, to: &str) -> Result<CashForms> {
    let days = cash_days(c, from, to)?;
    if days.is_empty() {
        return Err(Error("За цей період руху готівки немає.".into()));
    }
    let org = organization(c)?;
    Ok(CashForms {
        book: book(&org, &days),
        journal: journal(&org, from, to, &days),
        days: days.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn balances_sheets_and_lines_by_day() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.oblik");
        oblik_storage::create(&path).unwrap();
        let c = oblik_storage::open(&path).unwrap();
        c.execute_batch(
            "INSERT INTO account VALUES (x'01','301','Каса',NULL,'301',0),
                 (x'02','361','Покупці',NULL,'361',0), (x'03','311','Банк',NULL,'311',0);
             INSERT INTO entry (period,doc,line,dt,ct,amount,active) VALUES
                 ('2025-12-30 10:00:00',x'aa',1,x'01',x'02',1000,1),
                 ('2026-01-02 10:00:00',x'bb',1,x'01',x'02',500,1),
                 ('2026-01-02 10:00:00',x'bb',2,x'01',x'02',200,1),
                 ('2026-01-02 12:00:00',x'cc',1,x'03',x'01',1500,1),
                 ('2026-01-05 09:00:00',x'dd',1,x'01',x'02',50,1),
                 ('2026-01-05 09:00:00',x'ee',1,x'01',x'02',999,0);",
        )
        .unwrap();
        let days = cash_days(&c, "2026-01-01", "2026-01-31").unwrap();
        assert_eq!(days.len(), 2);
        assert_eq!((days[0].sheet, days[1].sheet), (1, 2));
        assert_eq!((days[0].opening, days[0].closing), (1000, 200));
        assert_eq!((days[0].income, days[0].expense), (700, 1500));
        // дві проводки одного ордера — один рядок
        assert_eq!(days[0].lines.len(), 2);
        assert_eq!(days[0].lines[0].accounts, "361");
        assert_eq!(days[0].lines[1].accounts, "311");
        assert_eq!((days[1].opening, days[1].closing), (200, 250));
        // попередній рік має власну нумерацію
        let old = cash_days(&c, "2025-01-01", "2025-12-31").unwrap();
        assert_eq!(old[0].sheet, 1);
        let forms = cash_forms(&c, "2026-01-01", "2026-01-31").unwrap();
        assert!(forms.book.contains("КО-4") && forms.journal.contains("КО-3"));
        assert!(cash_forms(&c, "2027-01-01", "2027-01-31").is_err());
    }
}
