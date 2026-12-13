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
    trial_balance_for(c, from, to, "")
}

/// Порожній ключ — усі підприємства, дефіс — лише проводки без організації.
pub(crate) fn scope(company: &str) -> Result<Option<Vec<u8>>> {
    match company {
        "" | "-" => Ok(None),
        _ => Ok(Some(crate::unhex(company)?)),
    }
}

pub fn ledger_companies(c: &Connection) -> Result<Vec<(String, String)>> {
    let mut q = c.prepare("SELECT DISTINCT org FROM entry WHERE active=1 ORDER BY org")?;
    let mut companies = Vec::new();
    for row in q.query_map([], |r| r.get::<_, Option<Vec<u8>>>(0))? {
        match row? {
            None => companies.push(("-".into(), String::new())),
            Some(id) => companies.push((hex(&id), crate::presentation(c, &id)?)),
        }
    }
    companies.sort_by(|a, b| a.1.cmp(&b.1));
    Ok(companies)
}

pub fn trial_balance_for(c: &Connection, from: &str, to: &str, company: &str) -> Result<Balance> {
    // Відсутня організація в проводці та «Усі організації» у вікні —
    // різні випадки. Для першого потрібен SQL IS NULL. Для другого
    // окремий параметр ?3 вимикає відбір також для початкового сальдо.
    let org = scope(company)?;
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
               AND (?3 OR org IS ?4)
             GROUP BY {side}"
        ))?;
        let mut found = q.query((from, to, company.is_empty(), &org))?;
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

/// Звірка перед закриттям. Лише прямі рухи, без додавання дочірніх
/// рахунків удруге. Залишки попередніх років не списуємо автоматично.
#[derive(Serialize)]
pub struct ClosingRow {
    pub company: String,
    pub code: String,
    pub title: String,
    pub target: &'static str,
    pub cells: [String; 6],
}

fn result_account(code: &str, include_91: bool) -> Option<&'static str> {
    if code.starts_with("443") {
        return Some("");
    }
    match code.get(..2)? {
        "70" | "71" | "90" | "92" | "93" | "94" | "98" => Some("791"),
        "80" | "81" | "82" | "83" | "84" | "85" => Some("791"),
        "91" if include_91 => Some("791"),
        "72" | "73" | "95" | "96" => Some("792"),
        "74" | "97" => Some("793"),
        "79" | "91" => Some(""),
        _ => None,
    }
}

pub fn closing_review(c: &Connection, month: &str, include_91: bool) -> Result<Vec<ClosingRow>> {
    // Рухи до першого дня формують залишок, а не дохід цього місяця.
    // Наприклад, давня сума на 791 без жодної нової проводки повинна
    // бути видимою і на початку, і в кінці місяця. Проводок тут не пишемо.
    let range = crate::salary::parse_month(month)?;
    let mut query = c.prepare(
        "WITH movements AS (
            SELECT org, dt AS id, period, amount AS debit, 0 AS credit
            FROM entry WHERE active=1 AND period < date(?2,'+1 day')
            UNION ALL
            SELECT org, ct, period, 0, amount
            FROM entry WHERE active=1 AND period < date(?2,'+1 day')
         )
         SELECT m.org, a.code, a.title,
                sum(CASE WHEN period<?1 THEN debit-credit ELSE 0 END),
                sum(CASE WHEN period>=?1 THEN debit ELSE 0 END),
                sum(CASE WHEN period>=?1 THEN credit ELSE 0 END)
         FROM movements m JOIN account a ON a.id=m.id
         WHERE a.off_balance=0 AND (a.code GLOB '[789]*' OR a.code LIKE '443%')
         GROUP BY m.org, a.id ORDER BY m.org, a.ord, a.code, a.id",
    )?;
    let mut rows = query.query((range.first, range.last))?;
    let mut out = Vec::new();
    while let Some(r) = rows.next()? {
        let code: String = r.get(1)?;
        let Some(target) = result_account(&code, include_91) else {
            continue;
        };
        let sums = Sums {
            opening: r.get(3)?,
            debit: r.get(4)?,
            credit: r.get(5)?,
        };
        if sums == Sums::default() {
            continue;
        }
        let company = match r.get::<_, Option<Vec<u8>>>(0)? {
            Some(id) => crate::presentation(c, &id)?,
            None => String::new(),
        };
        out.push(ClosingRow {
            company,
            code,
            title: r.get(2)?,
            target,
            cells: split(sums).map(money),
        });
    }
    Ok(out)
}
