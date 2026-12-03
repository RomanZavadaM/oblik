//! Оборотно-сальдова відомість. Сальдо згорнуте по рахунку.
use crate::{check_date, hex, money};
use oblik_storage::rusqlite::Connection;
use oblik_storage::Result;
use serde::Serialize;
use std::collections::HashMap;

/// Суми в копійках; сальдо зі знаком (додатне — дебетове).
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Sums {
    pub opening: i64,
    pub debit: i64,
    pub credit: i64,
}

#[derive(Debug, Serialize)]
pub struct BalanceRow {
    pub id: String,
    pub code: String,
    pub title: String,
    pub level: usize,
    pub off_balance: bool,
    /// Сальдо Дт, Кт, оборот Дт, Кт, сальдо Дт, Кт.
    pub cells: [String; 6],
    #[serde(skip)]
    pub sums: Sums,
}

#[derive(Debug, Serialize)]
pub struct Balance {
    pub rows: Vec<BalanceRow>,
    /// Разом по балансових рахунках верхнього рівня.
    pub total: [String; 6],
    #[serde(skip)]
    pub total_kopecks: [i64; 6],
}

fn split(s: Sums) -> [i64; 6] {
    let closing = s.opening + s.debit - s.credit;
    [
        s.opening.max(0),
        (-s.opening).max(0),
        s.debit,
        s.credit,
        closing.max(0),
        (-closing).max(0),
    ]
}

struct Account {
    id: Vec<u8>,
    code: String,
    title: String,
    parent: Option<Vec<u8>>,
    off_balance: bool,
}

/// Перша й остання дата проводок.
pub fn period_of_data(c: &Connection) -> Result<Option<(String, String)>> {
    let (first, last): (Option<String>, Option<String>) = c.query_row(
        "SELECT min(period), max(period) FROM entry WHERE active = 1 AND period <> ''",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    Ok(first
        .zip(last)
        .map(|(a, b)| (a.chars().take(10).collect(), b.chars().take(10).collect())))
}

pub fn trial_balance(c: &Connection, from: &str, to: &str) -> Result<Balance> {
    check_date(from)?;
    check_date(to)?;
    let accounts: Vec<Account> = c
        .prepare("SELECT id, code, title, parent, off_balance FROM account ORDER BY ord, code")?
        .query_map([], |r| {
            Ok(Account {
                id: r.get(0)?,
                code: r.get(1)?,
                title: r.get(2)?,
                parent: r.get(3)?,
                off_balance: r.get(4)?,
            })
        })?
        .collect::<std::result::Result<_, _>>()?;
    let index: HashMap<&[u8], usize> = accounts
        .iter()
        .enumerate()
        .map(|(i, a)| (a.id.as_slice(), i))
        .collect();
    // ланцюжок «рахунок, його батьки»; обмежений на випадок циклу в даних
    let chain = |mut i: usize| {
        let mut out = vec![i];
        while let Some(p) = accounts[i]
            .parent
            .as_deref()
            .and_then(|p| index.get(p).copied())
        {
            if out.len() > 8 || out.contains(&p) {
                break;
            }
            out.push(p);
            i = p;
        }
        out
    };

    let mut sums = vec![Sums::default(); accounts.len()];
    for (side, sign) in [("dt", 1i64), ("ct", -1)] {
        let mut q = c.prepare(&format!(
            "SELECT {side},
                    sum(CASE WHEN period < ?1 THEN amount ELSE 0 END),
                    sum(CASE WHEN period >= ?1 THEN amount ELSE 0 END)
             FROM entry
             WHERE active = 1 AND {side} IS NOT NULL AND period <= ?2 || ' 23:59:59'
             GROUP BY {side}"
        ))?;
        let mut found = q.query([from, to])?;
        while let Some(r) = found.next()? {
            let id: Vec<u8> = r.get(0)?;
            let (before, within): (i64, i64) = (r.get(1)?, r.get(2)?);
            let Some(&i) = index.get(id.as_slice()) else {
                continue;
            };
            for a in chain(i) {
                sums[a].opening += sign * before;
                if sign > 0 {
                    sums[a].debit += within;
                } else {
                    sums[a].credit += within;
                }
            }
        }
    }

    // рахунок показується, якщо суми є в нього самого або в будь-якого субрахунку
    let mut used = vec![false; accounts.len()];
    for (i, s) in sums.iter().enumerate() {
        if *s != Sums::default() {
            for a in chain(i) {
                used[a] = true;
            }
        }
    }
    let mut rows = Vec::new();
    let mut total = [0i64; 6];
    for (i, a) in accounts.iter().enumerate() {
        let s = sums[i];
        if !used[i] {
            continue;
        }
        let level = chain(i).len() - 1;
        let cells = split(s);
        if level == 0 && !a.off_balance {
            for (t, v) in total.iter_mut().zip(cells) {
                *t += v;
            }
        }
        rows.push(BalanceRow {
            id: hex(&a.id),
            code: a.code.clone(),
            title: a.title.clone(),
            level,
            off_balance: a.off_balance,
            cells: cells.map(money),
            sums: s,
        });
    }
    Ok(Balance {
        rows,
        total: total.map(money),
        total_kopecks: total,
    })
}
