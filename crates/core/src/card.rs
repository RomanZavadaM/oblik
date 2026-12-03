//! Картка рахунку: проводки по рахунку разом із субрахунками та аналітикою.
use crate::{check_date, date_ua, hex, money, presentation, scaled, shown, unhex, unkey, PAGE};
use oblik_storage::rusqlite::{params_from_iter, types::Value, Connection, Row};
use oblik_storage::Result;
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize)]
pub struct CardRow {
    /// Ідентифікатор документа-реєстратора.
    pub id: Option<String>,
    pub period: String,
    pub document: String,
    pub debit_account: String,
    pub debit_analytics: String,
    pub debit_quantity: String,
    pub credit_account: String,
    pub credit_analytics: String,
    pub credit_quantity: String,
    pub amount: String,
    pub note: String,
    /// Куди ведуть рахунки та кожне значення аналітики.
    pub debit_account_link: Option<String>,
    pub credit_account_link: Option<String>,
    pub debit_links: Vec<Link>,
    pub credit_links: Vec<Link>,
}

/// Текст і картка об'єкта, на яку він веде (якщо веде).
#[derive(Debug, Serialize)]
pub struct Link {
    pub text: String,
    pub id: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Card {
    pub rows: Vec<CardRow>,
    pub total: usize,
}

pub(crate) const SUBTREE: &str = "WITH RECURSIVE sub(id) AS (
    SELECT ?1 UNION SELECT a.id FROM account a JOIN sub ON a.parent = sub.id)";

/// Відбір проводок за одним значенням аналітики.
#[derive(Debug, Deserialize)]
pub struct Only {
    pub kind: String,
    pub value: String,
}

pub(crate) const ENTRY_COLUMNS: &str = "period, doc, line, dt, ct, amount, qty_dt, qty_ct, note";

pub(crate) fn entry_row(c: &Connection, r: &Row) -> Result<CardRow> {
    let doc: Option<Vec<u8>> = r.get(1)?;
    let line: i64 = r.get(2)?;
    let name = |id: Option<Vec<u8>>| match id {
        Some(id) => presentation(c, &id),
        None => Ok(String::new()),
    };
    let quantity = |q: Option<i64>| {
        q.filter(|q| *q != 0)
            .map_or(String::new(), |q| scaled(q, 3))
    };
    let period: String = r.get(0)?;
    let dt: Option<Vec<u8>> = r.get(3)?;
    let ct: Option<Vec<u8>> = r.get(4)?;
    let debit_links = analytics(c, doc.as_deref(), line, 0)?;
    let credit_links = analytics(c, doc.as_deref(), line, 1)?;
    let joined = |links: &[Link]| {
        let texts: Vec<&str> = links.iter().map(|l| l.text.as_str()).collect();
        texts.join("; ")
    };
    Ok(CardRow {
        id: doc.as_deref().map(hex),
        period: date_ua(period.get(..10).unwrap_or(&period)),
        debit_analytics: joined(&debit_links),
        credit_analytics: joined(&credit_links),
        debit_account_link: dt.as_deref().map(hex),
        credit_account_link: ct.as_deref().map(hex),
        debit_links,
        credit_links,
        document: name(doc)?,
        debit_account: name(dt)?,
        credit_account: name(ct)?,
        amount: money(r.get(5)?),
        debit_quantity: quantity(r.get(6)?),
        credit_quantity: quantity(r.get(7)?),
        note: r.get::<_, Option<String>>(8)?.unwrap_or_default(),
    })
}

pub fn account_card(
    c: &Connection,
    account: &str,
    from: &str,
    to: &str,
    only: Option<&Only>,
    page: usize,
) -> Result<Card> {
    crate::links::ensure(c)?;
    check_date(from)?;
    check_date(to)?;
    let mut params = vec![
        Value::Blob(unhex(account)?),
        Value::Text(from.into()),
        Value::Text(format!("{to} 23:59:59")),
    ];
    let sides = match only {
        None => "dt IN (SELECT id FROM sub) OR ct IN (SELECT id FROM sub)".to_string(),
        Some(only) => {
            params.push(Value::Blob(unhex(&only.kind)?));
            params.push(unkey(&only.value)?);
            let side = |column: &str, side: u8| {
                format!(
                    "({column} IN (SELECT id FROM sub) AND (SELECT d.value FROM entry_dim d
                      WHERE d.doc IS entry.doc AND d.line = entry.line AND d.side = {side}
                        AND d.kind = ?4) IS ?5)"
                )
            };
            format!("{} OR {}", side("dt", 0), side("ct", 1))
        }
    };
    let condition = format!("active = 1 AND period >= ?2 AND period <= ?3 AND ({sides})");
    let total: i64 = c.query_row(
        &format!("{SUBTREE} SELECT count(*) FROM entry WHERE {condition}"),
        params_from_iter(&params),
        |r| r.get(0),
    )?;
    let mut q = c.prepare(&format!(
        "{SUBTREE} SELECT {ENTRY_COLUMNS} FROM entry
         WHERE {condition} ORDER BY period, doc, line LIMIT {PAGE} OFFSET {}",
        page * PAGE
    ))?;
    let mut found = q.query(params_from_iter(&params))?;
    let mut rows = Vec::new();
    while let Some(r) = found.next()? {
        rows.push(entry_row(c, r)?);
    }
    Ok(Card {
        rows,
        total: total as usize,
    })
}

/// Субконто однієї сторони проводки (0 — дебет, 1 — кредит).
fn analytics(c: &Connection, doc: Option<&[u8]>, line: i64, side: i64) -> Result<Vec<Link>> {
    let mut q = c.prepare_cached(
        "SELECT value FROM entry_dim WHERE doc IS ?1 AND line = ?2 AND side = ?3 ORDER BY rowid",
    )?;
    let mut found = q.query((doc, line, side))?;
    let mut out = Vec::new();
    while let Some(r) = found.next()? {
        let value = r.get_ref(0)?;
        let text = shown(c, value)?;
        if !text.is_empty() {
            out.push(Link {
                text,
                id: crate::links::link(c, value)?,
            });
        }
    }
    Ok(out)
}
