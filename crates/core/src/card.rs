//! Картка рахунку: проводки по рахунку разом із субрахунками та аналітикою.
use crate::{check_date, date_ua, money, presentation, scaled, shown, unhex, PAGE};
use oblik_storage::rusqlite::{types::Value, Connection};
use oblik_storage::Result;
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct CardRow {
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
}

#[derive(Debug, Serialize)]
pub struct Card {
    pub rows: Vec<CardRow>,
    pub total: usize,
}

const SUBTREE: &str = "WITH RECURSIVE sub(id) AS (
    SELECT ?1 UNION SELECT a.id FROM account a JOIN sub ON a.parent = sub.id)";

pub fn account_card(
    c: &Connection,
    account: &str,
    from: &str,
    to: &str,
    page: usize,
) -> Result<Card> {
    check_date(from)?;
    check_date(to)?;
    let account = Value::Blob(unhex(account)?);
    let condition = "active = 1 AND period >= ?2 AND period <= ?3 || ' 23:59:59'
        AND (dt IN (SELECT id FROM sub) OR ct IN (SELECT id FROM sub))";
    let total: i64 = c.query_row(
        &format!("{SUBTREE} SELECT count(*) FROM entry WHERE {condition}"),
        (&account, from, to),
        |r| r.get(0),
    )?;
    let mut q = c.prepare(&format!(
        "{SUBTREE} SELECT period, doc, line, dt, ct, amount, qty_dt, qty_ct, note FROM entry
         WHERE {condition} ORDER BY period, doc, line LIMIT {PAGE} OFFSET ?4"
    ))?;
    let mut found = q.query((&account, from, to, (page * PAGE) as i64))?;
    let mut rows = Vec::new();
    while let Some(r) = found.next()? {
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
        rows.push(CardRow {
            period: date_ua(period.get(..10).unwrap_or(&period)),
            debit_analytics: analytics(c, doc.as_deref(), line, 0)?,
            credit_analytics: analytics(c, doc.as_deref(), line, 1)?,
            document: name(doc)?,
            debit_account: name(r.get(3)?)?,
            credit_account: name(r.get(4)?)?,
            amount: money(r.get(5)?),
            debit_quantity: quantity(r.get(6)?),
            credit_quantity: quantity(r.get(7)?),
            note: r.get::<_, Option<String>>(8)?.unwrap_or_default(),
        });
    }
    Ok(Card {
        rows,
        total: total as usize,
    })
}

/// Субконто однієї сторони проводки (0 — дебет, 1 — кредит).
fn analytics(c: &Connection, doc: Option<&[u8]>, line: i64, side: i64) -> Result<String> {
    let mut q = c.prepare_cached(
        "SELECT value FROM entry_dim WHERE doc IS ?1 AND line = ?2 AND side = ?3 ORDER BY rowid",
    )?;
    let mut found = q.query((doc, line, side))?;
    let mut out = Vec::new();
    while let Some(r) = found.next()? {
        let text = shown(c, r.get_ref(0)?)?;
        if !text.is_empty() {
            out.push(text);
        }
    }
    Ok(out.join("; "))
}
