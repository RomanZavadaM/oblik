//! Акт звірки за даними обліку: рухи контрагента по рахунках розрахунків за період.
//! Лише читання; сальдо згорнуте за всіма рахунками 36, 37, 63 і 68.
use crate::print::template::{render, Data};
use crate::{check_date, date_ua, hex, money, presentation, unhex};
use oblik_storage::rusqlite::{Connection, OptionalExtension};
use oblik_storage::Result;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Serialize)]
pub struct ReconcileParty {
    pub id: String,
    pub title: String,
}

#[derive(Debug, Serialize)]
pub struct ReconcileRow {
    /// Ідентифікатор документа-реєстратора.
    pub id: Option<String>,
    pub date: String,
    pub document: String,
    pub accounts: String,
    pub debit: String,
    pub credit: String,
}

#[derive(Debug, Default, Serialize)]
pub struct Reconciliation {
    pub rows: Vec<ReconcileRow>,
    pub opening_debit: String,
    pub opening_credit: String,
    pub turnover_debit: String,
    pub turnover_credit: String,
    pub closing_debit: String,
    pub closing_credit: String,
}

const SETTLEMENT: &str = "SELECT id FROM account WHERE off_balance = 0
    AND substr(code, 1, 2) IN ('36', '37', '63', '68')";

/// Контрагенти, що трапляються в аналітиці проводок, за назвою.
pub fn reconcile_parties(c: &Connection) -> Result<Vec<ReconcileParty>> {
    crate::links::ensure(c)?;
    let mut q = c.prepare(
        "SELECT DISTINCT d.value FROM entry_dim d JOIN object o ON o.id = d.value
         JOIN src_table t ON t.id = o.table_id WHERE t.name = 'Контрагенты'",
    )?;
    let ids: Vec<Vec<u8>> = q
        .query_map([], |r| r.get(0))?
        .collect::<std::result::Result<_, _>>()?;
    let mut out = Vec::new();
    for id in ids {
        out.push(ReconcileParty {
            title: presentation(c, &id)?,
            id: hex(&id),
        });
    }
    out.sort_by_cached_key(|p| p.title.to_lowercase());
    Ok(out)
}

#[derive(Default)]
struct Moves {
    accounts: BTreeSet<String>,
    debit: i64,
    credit: i64,
}

pub fn reconcile(c: &Connection, party: &str, from: &str, to: &str) -> Result<Reconciliation> {
    check_date(from)?;
    check_date(to)?;
    let party = unhex(party)?;
    let last = format!("{to} 23:59:59");
    let mut opening = 0i64;
    let mut moves: BTreeMap<(String, Option<Vec<u8>>), Moves> = BTreeMap::new();
    for (column, side) in [("dt", 0), ("ct", 1)] {
        let mut q = c.prepare(&format!(
            "SELECT substr(e.period, 1, 10), e.doc, e.{column}, e.amount FROM entry e
             WHERE e.active = 1 AND e.period <= ?2 AND e.{column} IN ({SETTLEMENT})
               AND EXISTS (SELECT 1 FROM entry_dim d WHERE d.doc IS e.doc
                   AND d.line = e.line AND d.side = {side} AND d.value = ?1)"
        ))?;
        let mut found = q.query((&party, &last))?;
        while let Some(r) = found.next()? {
            let date: String = r.get(0)?;
            let account: Vec<u8> = r.get(2)?;
            let amount: i64 = r.get(3)?;
            let signed = if side == 0 { amount } else { -amount };
            if date.as_str() < from {
                opening += signed;
                continue;
            }
            let code: Option<String> = c
                .prepare_cached("SELECT code FROM account WHERE id = ?1")?
                .query_row([&account], |r| r.get(0))
                .optional()?;
            let row = moves.entry((date, r.get(1)?)).or_default();
            row.accounts.extend(code);
            if side == 0 {
                row.debit += amount;
            } else {
                row.credit += amount;
            }
        }
    }
    let debit: i64 = moves.values().map(|m| m.debit).sum();
    let credit: i64 = moves.values().map(|m| m.credit).sum();
    let closing = opening + debit - credit;
    let mut rows = Vec::new();
    for ((date, doc), m) in moves {
        rows.push(ReconcileRow {
            id: doc.as_deref().map(hex),
            date: date_ua(&date),
            document: match &doc {
                Some(id) => presentation(c, id)?,
                None => String::new(),
            },
            accounts: m.accounts.into_iter().collect::<Vec<_>>().join(", "),
            debit: money(m.debit),
            credit: money(m.credit),
        });
    }
    Ok(Reconciliation {
        rows,
        opening_debit: money(opening.max(0)),
        opening_credit: money((-opening).max(0)),
        turnover_debit: money(debit),
        turnover_credit: money(credit),
        closing_debit: money(closing.max(0)),
        closing_credit: money((-closing).max(0)),
    })
}

/// Назва підприємства бази: одна база — одне підприємство; якщо їх кілька, не вгадуємо.
fn organization(c: &Connection) -> Result<String> {
    let mut q = c.prepare(
        "SELECT o.id FROM object o JOIN src_table t ON t.id = o.table_id
         WHERE t.name = 'Организации' LIMIT 2",
    )?;
    let ids: Vec<Vec<u8>> = q
        .query_map([], |r| r.get(0))?
        .collect::<std::result::Result<_, _>>()?;
    match ids.as_slice() {
        [id] => presentation(c, id),
        _ => Ok(String::new()),
    }
}

/// Друкована форма акта: ті самі рядки, що й на екрані, і місця для підписів.
pub fn reconcile_form(c: &Connection, party: &str, from: &str, to: &str) -> Result<String> {
    let act = reconcile(c, party, from, to)?;
    let partner = presentation(c, &unhex(party)?)?;
    let rows = act
        .rows
        .iter()
        .map(|r| {
            let mut row = Data::default();
            row.set("date", r.date.as_str())
                .set("document", r.document.as_str())
                .set("accounts", r.accounts.as_str())
                .set("debit", r.debit.as_str())
                .set("credit", r.credit.as_str());
            row
        })
        .collect();
    let closing = match (act.closing_debit.as_str(), act.closing_credit.as_str()) {
        ("", "") => String::new(),
        (debit, "") => format!("дебет {debit}"),
        (_, credit) => format!("кредит {credit}"),
    };
    let mut data = Data::default();
    data.list("rows", rows)
        .set("from", date_ua(from))
        .set("to", date_ua(to))
        .set("org", organization(c)?)
        .set("partner", partner)
        .set("opening_debit", act.opening_debit)
        .set("opening_credit", act.opening_credit)
        .set("turnover_debit", act.turnover_debit)
        .set("turnover_credit", act.turnover_credit)
        .set("closing_debit", act.closing_debit)
        .set("closing_credit", act.closing_credit)
        .set("closing", closing);
    render(include_str!("../forms/reconcile_report.html"), &data)
}
