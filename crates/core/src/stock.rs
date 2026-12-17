//! Залишки й рух запасів за даними обліку: рахунки 20, 22 і 28 у розрізі номенклатури та складів.
//! Лише читання; кількість і сума беруться з проводок.
use crate::{check_date, presentation, scaled};
use oblik_storage::rusqlite::{types::Value, Connection};
use oblik_storage::{Error, Result};
use serde::Serialize;
use std::collections::BTreeMap;

/// Порожній рядок означає нуль.
#[derive(Debug, Default, Serialize)]
pub struct StockRow {
    pub account: String,
    pub item: String,
    pub store: String,
    pub opening_quantity: String,
    pub opening: String,
    pub in_quantity: String,
    pub incoming: String,
    pub out_quantity: String,
    pub outgoing: String,
    pub closing_quantity: String,
    pub closing: String,
}

#[derive(Debug, Default, Serialize)]
pub struct Stock {
    pub rows: Vec<StockRow>,
    /// Лише суми: кількості різних запасів не складаються.
    pub opening: String,
    pub incoming: String,
    pub outgoing: String,
    pub closing: String,
}

#[derive(Default)]
struct Moves {
    opening: i64,
    opening_quantity: i64,
    incoming: i64,
    in_quantity: i64,
    outgoing: i64,
    out_quantity: i64,
}

type Key = (String, Option<Vec<u8>>, Option<Vec<u8>>);

fn shown(value: i64, scale: u32) -> String {
    if value == 0 {
        String::new()
    } else {
        scaled(value, scale)
    }
}

/// Значення аналітики сторони проводки, що є об'єктом вказаного довідника.
fn dimension(side: u8, table: &str) -> String {
    format!(
        "(SELECT d.value FROM entry_dim d JOIN object o ON o.id = d.value
          JOIN src_table t ON t.id = o.table_id
          WHERE d.doc IS e.doc AND d.line = e.line AND d.side = {side} AND t.name = '{table}'
          LIMIT 1)"
    )
}

pub fn stock(c: &Connection, from: &str, to: &str) -> Result<Stock> {
    check_date(from)?;
    check_date(to)?;
    crate::links::ensure(c)?;
    let last = format!("{to} 23:59:59");
    let mut groups: BTreeMap<Key, Moves> = BTreeMap::new();
    for (column, side, quantity) in [("dt", 0u8, "qty_dt"), ("ct", 1, "qty_ct")] {
        let item = dimension(side, "Номенклатура");
        let store = dimension(side, "Склады");
        let mut q = c.prepare(&format!(
            "SELECT a.code, {item}, {store}, substr(e.period, 1, 10), e.amount,
                    ifnull(e.{quantity}, 0)
             FROM entry e JOIN account a ON a.id = e.{column}
             WHERE e.active = 1 AND e.period <= ?1 AND a.off_balance = 0
               AND substr(a.code, 1, 2) IN ('20', '22', '28')"
        ))?;
        let mut found = q.query([&last])?;
        while let Some(r) = found.next()? {
            let blob = |value: Value| match value {
                Value::Blob(id) => Some(id),
                _ => None,
            };
            let key = (r.get(0)?, blob(r.get(1)?), blob(r.get(2)?));
            let date: String = r.get(3)?;
            let (amount, count): (i64, i64) = (r.get(4)?, r.get(5)?);
            let m = groups.entry(key).or_default();
            if date.as_str() < from {
                let sign = if side == 0 { 1 } else { -1 };
                m.opening += sign * amount;
                m.opening_quantity += sign * count;
            } else if side == 0 {
                m.incoming += amount;
                m.in_quantity += count;
            } else {
                m.outgoing += amount;
                m.out_quantity += count;
            }
        }
    }
    let mut totals = Moves::default();
    let mut rows = Vec::new();
    for ((account, item, store), m) in groups {
        let closing = m.opening + m.incoming - m.outgoing;
        let closing_quantity = m.opening_quantity + m.in_quantity - m.out_quantity;
        let all = [
            m.opening,
            m.opening_quantity,
            m.incoming,
            m.in_quantity,
            m.outgoing,
            m.out_quantity,
        ];
        if all.iter().all(|v| *v == 0) {
            continue;
        }
        totals.opening += m.opening;
        totals.incoming += m.incoming;
        totals.outgoing += m.outgoing;
        let name = |id: Option<Vec<u8>>| match id {
            Some(id) => presentation(c, &id),
            None => Ok(String::new()),
        };
        rows.push(StockRow {
            account,
            item: name(item)?,
            store: name(store)?,
            opening_quantity: shown(m.opening_quantity, 3),
            opening: shown(m.opening, 2),
            in_quantity: shown(m.in_quantity, 3),
            incoming: shown(m.incoming, 2),
            out_quantity: shown(m.out_quantity, 3),
            outgoing: shown(m.outgoing, 2),
            closing_quantity: shown(closing_quantity, 3),
            closing: shown(closing, 2),
        });
        if rows.len() > 50000 {
            return Err(Error("Звузьте період звіту.".into()));
        }
    }
    rows.sort_by_cached_key(|r| {
        (
            r.account.clone(),
            r.item.to_lowercase(),
            r.store.to_lowercase(),
        )
    });
    Ok(Stock {
        rows,
        opening: shown(totals.opening, 2),
        incoming: shown(totals.incoming, 2),
        outgoing: shown(totals.outgoing, 2),
        closing: shown(totals.opening + totals.incoming - totals.outgoing, 2),
    })
}
