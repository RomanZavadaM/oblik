//! Контрольні показники за активними рядками регістру. Жодних ставок або кодів звіту.
use crate::salary::{parse_month, rescale, Src};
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

pub(crate) fn label(c: &Connection, value: Value) -> Result<String> {
    match value {
        Value::Blob(id) if id.iter().any(|b| *b != 0) => presentation(c, &id),
        Value::Text(s) if !s.is_empty() => Ok(s),
        Value::Integer(i) => Ok(i.to_string()),
        _ => Ok("—".into()),
    }
}

/// Точність поля «Сумма»: у реальних базах 1С це 6 знаків, у спрощених — 2.
/// Решта сум регістру має рівно 2 знаки. Усе зводимо до копійок після підсумовування.
pub(crate) fn amount_scale(src: &Src) -> Option<u32> {
    src.scales
        .get("Сумма")
        .copied()
        .filter(|s| (2..=6).contains(s))
}

pub(crate) fn exact(src: &Src, names: &[&str]) -> bool {
    names
        .iter()
        .filter(|n| **n != "Сумма")
        .all(|n| src.scales.get(*n) == Some(&2))
}

pub(crate) fn incomplete() -> Error {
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
    let Some(own) = amount_scale(&src) else {
        return Err(incomplete());
    };
    if required.iter().any(|name| t.column(name).is_none()) || !exact(&src, &amounts) {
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
        let total = rescale(r.get::<_, i64>(5)?, own, 2);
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

#[derive(Debug, Serialize)]
pub struct EsvPerson {
    pub organization: String,
    pub person: String,
    pub tax_code: String,
    pub records: i64,
    pub accrued: String,
    pub base: String,
    pub contribution: String,
    pub extra_base: String,
    pub extra: String,
    pub total_base: String,
    pub total: String,
}

#[derive(Debug, Serialize)]
pub struct EsvPeople {
    pub rows: Vec<EsvPerson>,
    pub totals: EsvPerson,
}

#[derive(Default)]
struct Amounts {
    records: i64,
    accrued: i64,
    total_base: i64,
    total: i64,
    extra_base: i64,
    extra: i64,
}

impl Amounts {
    fn add(&mut self, other: &Amounts) -> Result<()> {
        let sum = |a: i64, b: i64| a.checked_add(b).ok_or_else(incomplete);
        self.records = sum(self.records, other.records)?;
        self.accrued = sum(self.accrued, other.accrued)?;
        self.total_base = sum(self.total_base, other.total_base)?;
        self.total = sum(self.total, other.total)?;
        self.extra_base = sum(self.extra_base, other.extra_base)?;
        self.extra = sum(self.extra, other.extra)?;
        Ok(())
    }

    fn shown(&self, organization: String, person: String, tax_code: String) -> Result<EsvPerson> {
        let base = self
            .total_base
            .checked_sub(self.extra_base)
            .ok_or_else(incomplete)?;
        let contribution = self.total.checked_sub(self.extra).ok_or_else(incomplete)?;
        Ok(EsvPerson {
            organization,
            person,
            tax_code,
            records: self.records,
            accrued: scaled(self.accrued, 2),
            base: scaled(base, 2),
            contribution: scaled(contribution, 2),
            extra_base: scaled(self.extra_base, 2),
            extra: scaled(self.extra, 2),
            total_base: scaled(self.total_base, 2),
            total: scaled(self.total, 2),
        })
    }
}

/// Прізвище та податковий номер із картки фізособи; порожні, якщо картки немає.
pub(crate) fn person_card(c: &Connection, id: &[u8]) -> Result<(String, String)> {
    let Some(people) = crate::meta::table(c, "ФизическиеЛица", None)? else {
        return Ok((String::new(), String::new()));
    };
    let found = people.rows(c, "ID", &Value::Blob(id.to_vec()))?;
    let row = found.first();
    let text = |name: &str| match row.and_then(|r| r.get(name)) {
        Some(Value::Text(t)) => t.trim().to_owned(),
        _ => String::new(),
    };
    let name = text("ФИО");
    let name = if name.is_empty() {
        text("Description")
    } else {
        name
    };
    Ok((name, text("КодПоДРФО")))
}

/// Відомість по особах за місяць: ті самі активні рядки регістру, що й у
/// контрольному перегляді, але згруповані за фізособою. Без кодів форми.
pub fn esv_people(c: &Connection, month: &str) -> Result<EsvPeople> {
    let m = parse_month(month)?;
    let src = Src::open(c, "ЕСВПоСотрудникам", Some("Регістр накопичення"))?;
    let t = &src.t;
    let amounts = [
        "БазаВзноса",
        "Сумма",
        "БазаДоначисление",
        "РезультатДоначисление",
    ];
    let required = ["Period", "Active", "Организация", "ФизическоеЛицо"];
    let Some(own) = amount_scale(&src) else {
        return Err(incomplete());
    };
    if required.iter().any(|name| t.column(name).is_none())
        || !exact(&src, &amounts)
        || (t.column("База").is_some() && src.scales.get("База") != Some(&2))
    {
        return Err(incomplete());
    }

    let [period, active, org, person] = required.map(|name| t.sql(name));
    let [base, amount, extra_base, extra] = amounts.map(|name| t.sql(name));
    let accrued = t.sql("База");
    let sql = format!(
        "SELECT {org}, {person}, count(*), sum(coalesce({accrued},0)), sum({base}), sum({amount}),
                sum(coalesce({extra_base},0)), sum(coalesce({extra},0)), count({base}), count({amount})
         FROM t{} WHERE {active}=1 AND substr({period},1,10) BETWEEN ?1 AND ?2
         GROUP BY 1,2",
        t.id
    );
    let mut statement = c.prepare(&sql)?;
    let mut found = statement.query([m.first, m.last])?;
    let mut list = Vec::new();
    while let Some(r) = found.next()? {
        let records: i64 = r.get(2)?;
        if records != r.get::<_, i64>(8)? || records != r.get::<_, i64>(9)? {
            return Err(incomplete());
        }
        let sums = Amounts {
            records,
            accrued: r.get(3)?,
            total_base: r.get(4)?,
            total: rescale(r.get::<_, i64>(5)?, own, 2),
            extra_base: r.get(6)?,
            extra: r.get(7)?,
        };
        let who: Value = r.get(1)?;
        let (card_name, tax_code) = match &who {
            Value::Blob(id) => person_card(c, id)?,
            _ => (String::new(), String::new()),
        };
        let name = if card_name.is_empty() {
            label(c, who)?
        } else {
            card_name
        };
        list.push((label(c, r.get(0)?)?, name, tax_code, sums));
    }
    list.sort_by_cached_key(|e| (e.0.clone(), e.1.clone(), e.2.clone()));
    let mut all = Amounts::default();
    let mut rows = Vec::new();
    for (organization, name, tax_code, sums) in list {
        all.add(&sums)?;
        rows.push(sums.shown(organization, name, tax_code)?);
    }
    let totals = all.shown("Разом".into(), String::new(), String::new())?;
    Ok(EsvPeople { rows, totals })
}
