//! Відомість по аналітиці (субконто) рахунку з розгорнутим сальдо.
use crate::card::SUBTREE;
use crate::{check_date, hex, key, money, presentation, scaled, shown, unhex, unkey};
use oblik_storage::rusqlite::{types::Value, types::ValueRef, Connection};
use oblik_storage::Result;
use serde::Serialize;
use std::collections::HashMap;

/// Вид субконто.
#[derive(Debug, Serialize)]
pub struct Kind {
    pub id: String,
    pub title: String,
}

#[derive(Debug, Serialize)]
pub struct AnalyticsRow {
    /// Картка об'єкта цього рядка.
    pub link: Option<String>,
    pub key: String,
    pub title: String,
    /// Сальдо Дт, Кт, оборот Дт, Кт, сальдо Дт, Кт.
    pub cells: [String; 6],
    pub quantity: String,
}

#[derive(Debug, Serialize)]
pub struct Analytics {
    pub rows: Vec<AnalyticsRow>,
    /// Розгорнуті підсумки: дебетові й кредитові залишки груп додаються окремо.
    pub total: [String; 6],
    #[serde(skip)]
    pub total_kopecks: [i64; 6],
}

/// Види аналітики, що трапляються в проводках рахунку.
pub fn analytics_kinds(c: &Connection, account: &str) -> Result<Vec<Kind>> {
    analytics_kinds_for(c, account, "")
}

pub fn analytics_kinds_for(c: &Connection, account: &str, company: &str) -> Result<Vec<Kind>> {
    let org = crate::balance::scope(company)?;
    let account = Value::Blob(unhex(account)?);
    let side = |column: &str, side: u8| {
        format!(
            "SELECT d.kind FROM entry e JOIN entry_dim d
               ON d.doc IS e.doc AND d.line = e.line AND d.side = {side}
             WHERE e.{column} IN (SELECT id FROM sub) AND (?2 OR e.org IS ?3)"
        )
    };
    let mut q = c.prepare(&format!(
        "{SUBTREE} {} UNION {}",
        side("dt", 0),
        side("ct", 1)
    ))?;
    let ids: Vec<Option<Vec<u8>>> = q
        .query_map((account, company.is_empty(), org), |r| r.get(0))?
        .collect::<std::result::Result<_, _>>()?;
    let mut out = Vec::new();
    for id in ids.into_iter().flatten() {
        out.push(Kind {
            title: presentation(c, &id)?,
            id: hex(&id),
        });
    }
    out.sort_by_cached_key(|k| k.title.to_lowercase());
    Ok(out)
}

#[derive(Default)]
struct Group {
    title: String,
    opening: i64,
    debit: i64,
    credit: i64,
    quantity: i64,
}

pub fn analytics(
    c: &Connection,
    account: &str,
    kind: &str,
    from: &str,
    to: &str,
) -> Result<Analytics> {
    analytics_for(c, account, kind, from, to, "")
}

pub fn analytics_for(
    c: &Connection,
    account: &str,
    kind: &str,
    from: &str,
    to: &str,
    company: &str,
) -> Result<Analytics> {
    let org = crate::balance::scope(company)?;
    check_date(from)?;
    check_date(to)?;
    let account = Value::Blob(unhex(account)?);
    let kind = Value::Blob(unhex(kind)?);
    let mut groups: HashMap<String, Group> = HashMap::new();
    for (column, side, quantity, sign) in [("dt", 0, "qty_dt", 1i64), ("ct", 1, "qty_ct", -1)] {
        let mut q = c.prepare(&format!(
            "{SUBTREE} SELECT d.value,
                    sum(CASE WHEN e.period < ?3 THEN e.amount ELSE 0 END),
                    sum(CASE WHEN e.period >= ?3 THEN e.amount ELSE 0 END),
                    sum(ifnull(e.{quantity}, 0))
             FROM entry e LEFT JOIN entry_dim d
               ON d.doc IS e.doc AND d.line = e.line AND d.side = {side} AND d.kind = ?2
             WHERE e.active = 1 AND e.{column} IN (SELECT id FROM sub)
               AND e.period <= ?4 || ' 23:59:59'
               AND (?5 OR e.org IS ?6)
             GROUP BY d.value"
        ))?;
        let mut found = q.query((&account, &kind, from, to, company.is_empty(), &org))?;
        while let Some(r) = found.next()? {
            let k = key(r.get_ref(0)?);
            let title = shown(c, r.get_ref(0)?)?;
            let (before, within, qty): (i64, i64, i64) = (r.get(1)?, r.get(2)?, r.get(3)?);
            let g = groups.entry(k).or_default();
            g.title = title;
            g.opening += sign * before;
            if sign > 0 {
                g.debit += within;
            } else {
                g.credit += within;
            }
            g.quantity += sign * qty;
        }
    }
    let mut list: Vec<(String, Group)> = groups
        .into_iter()
        .filter(|(_, g)| (g.opening, g.debit, g.credit, g.quantity) != (0, 0, 0, 0))
        .collect();
    list.sort_by_cached_key(|(k, g)| (g.title.to_lowercase(), k.clone()));
    let mut total = [0i64; 6];
    crate::links::ensure(c)?;
    let rows = list
        .into_iter()
        .map(|(key, g)| {
            let link = match unkey(&key)? {
                Value::Blob(id) => crate::links::link(c, ValueRef::Blob(&id))?,
                _ => None,
            };
            let closing = g.opening + g.debit - g.credit;
            let cells = [
                g.opening.max(0),
                (-g.opening).max(0),
                g.debit,
                g.credit,
                closing.max(0),
                (-closing).max(0),
            ];
            for (t, v) in total.iter_mut().zip(cells) {
                *t += v;
            }
            Ok(AnalyticsRow {
                link,
                key,
                title: if g.title.is_empty() {
                    "(не заповнено)".into()
                } else {
                    g.title
                },
                cells: cells.map(money),
                quantity: if g.quantity == 0 {
                    String::new()
                } else {
                    scaled(g.quantity, 3)
                },
            })
        })
        .collect::<Result<_>>()?;
    Ok(Analytics {
        rows,
        total: total.map(money),
        total_kopecks: total,
    })
}
