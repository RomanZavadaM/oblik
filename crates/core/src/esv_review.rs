//! Контрольні показники за активними рядками регістру. Жодних ставок або кодів звіту.
use crate::salary::{parse_month, Src};
use crate::{presentation, scaled};
use oblik_storage::rusqlite::{types::Value, Connection};
use oblik_storage::{Error, Result};
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct EsvReview {
    pub organization: String,
    pub article: String,
    pub kind: String,
    pub records: i64,
    pub base: String,
    pub contribution: String,
    pub extra_base: String,
    pub extra: String,
    pub total_base: String,
    pub total: String,
}

fn label(c: &Connection, value: Value) -> Result<String> {
    match value {
        Value::Blob(id) if id.iter().any(|b| *b != 0) => presentation(c, &id),
        Value::Text(s) if !s.is_empty() => Ok(s),
        Value::Integer(i) => Ok(i.to_string()),
        _ => Ok("—".into()),
    }
}

fn incomplete() -> Error {
    Error("Перевірте поля та точність сум у регістрі ЄСВ.".into())
}

pub fn esv_review(c: &Connection, month: &str) -> Result<Vec<EsvReview>> {
    let m = parse_month(month)?;
    let src = Src::open(c, "ЕСВПоСотрудникам", Some("Регістр накопичення"))?;
    let t = &src.t;
    let amounts = [
        "БазаВзноса",
        "Сумма",
        "БазаДоначисление",
        "РезультатДоначисление",
    ];
    let required = [
        "Period",
        "Active",
        "Организация",
        "СтатьяНалоговойДекларации",
        "ТипНачисления",
    ];
    if required.iter().any(|name| t.column(name).is_none())
        || amounts.iter().any(|name| src.scales.get(*name) != Some(&2))
    {
        return Err(incomplete());
    }

    let [period, active, org, article, kind] = required.map(|name| t.sql(name));
    let [base, amount, extra_base, extra] = amounts.map(|name| t.sql(name));
    let sql = format!(
        "SELECT {org}, {article}, {kind}, count(*),
                sum({base}), sum({amount}), sum(coalesce({extra_base},0)), sum(coalesce({extra},0)),
                count({base}), count({amount})
         FROM t{} WHERE {active}=1 AND substr({period},1,10) BETWEEN ?1 AND ?2
         GROUP BY 1,2,3 ORDER BY 1,2,3",
        t.id
    );
    let mut statement = c.prepare(&sql)?;
    let mut rows = statement.query([m.first, m.last])?;
    let mut out = Vec::new();
    while let Some(r) = rows.next()? {
        let records: i64 = r.get(3)?;
        if records != r.get::<_, i64>(8)? || records != r.get::<_, i64>(9)? {
            return Err(incomplete());
        }
        let total_base: i64 = r.get(4)?;
        let total: i64 = r.get(5)?;
        let extra_base: i64 = r.get(6)?;
        let extra: i64 = r.get(7)?;
        let base = total_base.checked_sub(extra_base).ok_or_else(incomplete)?;
        let amount = total.checked_sub(extra).ok_or_else(incomplete)?;
        out.push(EsvReview {
            organization: label(c, r.get(0)?)?,
            article: label(c, r.get(1)?)?,
            kind: label(c, r.get(2)?)?,
            records,
            base: scaled(base, 2),
            contribution: scaled(amount, 2),
            extra_base: scaled(extra_base, 2),
            extra: scaled(extra, 2),
            total_base: scaled(total_base, 2),
            total: scaled(total, 2),
        });
    }
    Ok(out)
}
