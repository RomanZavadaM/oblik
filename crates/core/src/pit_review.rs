//! Контрольні показники ПДФО по особах за активними рядками регістру.
//! Лише нараховане: виплата й перерахування тут не обчислюються, граф звіту немає.
use crate::esv_review::{label, person_card};
use crate::salary::{parse_month, Src};
use crate::scaled;
use oblik_storage::rusqlite::{types::Value, Connection};
use oblik_storage::{Error, Result};
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct PitPerson {
    pub organization: String,
    pub person: String,
    pub tax_code: String,
    pub income_kind: String,
    pub records: i64,
    pub income: String,
    pub tax: String,
}

#[derive(Debug, Serialize)]
pub struct PitPeople {
    pub rows: Vec<PitPerson>,
    pub totals: PitPerson,
}

fn incomplete() -> Error {
    Error("Перевірте поля та точність сум у регістрі ПДФО.".into())
}

pub fn pit_people(c: &Connection, month: &str) -> Result<PitPeople> {
    let m = parse_month(month)?;
    let src = Src::open(c, "НДФЛПоСотрудникам", Some("Регістр накопичення"))?;
    let t = &src.t;
    let required = [
        "Period",
        "Active",
        "Организация",
        "ФизическоеЛицо",
        "ДоходНДФЛ",
    ];
    let amounts = ["Доход", "Налог"];
    if required.iter().any(|name| t.column(name).is_none())
        || amounts.iter().any(|name| src.scales.get(*name) != Some(&2))
    {
        return Err(incomplete());
    }
    let [period, active, org, person, kind] = required.map(|name| t.sql(name));
    let [income, tax] = amounts.map(|name| t.sql(name));
    let sql = format!(
        "SELECT {org}, {person}, {kind}, count(*), sum({income}), sum({tax}),
                count({income}), count({tax})
         FROM t{} WHERE {active}=1 AND substr({period},1,10) BETWEEN ?1 AND ?2
         GROUP BY 1,2,3",
        t.id
    );
    let mut statement = c.prepare(&sql)?;
    let mut found = statement.query([m.first, m.last])?;
    let mut rows = Vec::new();
    let (mut records, mut income_sum, mut tax_sum) = (0_i64, 0_i64, 0_i64);
    while let Some(r) = found.next()? {
        let count: i64 = r.get(3)?;
        if count != r.get::<_, i64>(6)? || count != r.get::<_, i64>(7)? {
            return Err(incomplete());
        }
        let (income, tax): (i64, i64) = (r.get(4)?, r.get(5)?);
        records = records.checked_add(count).ok_or_else(incomplete)?;
        income_sum = income_sum.checked_add(income).ok_or_else(incomplete)?;
        tax_sum = tax_sum.checked_add(tax).ok_or_else(incomplete)?;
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
        rows.push(PitPerson {
            organization: label(c, r.get(0)?)?,
            person: name,
            tax_code,
            income_kind: label(c, r.get(2)?)?,
            records: count,
            income: scaled(income, 2),
            tax: scaled(tax, 2),
        });
    }
    rows.sort_by(|a, b| {
        a.organization
            .cmp(&b.organization)
            .then_with(|| a.person.cmp(&b.person))
            .then_with(|| a.income_kind.cmp(&b.income_kind))
    });
    let totals = PitPerson {
        organization: "Разом".into(),
        person: String::new(),
        tax_code: String::new(),
        income_kind: String::new(),
        records,
        income: scaled(income_sum, 2),
        tax: scaled(tax_sum, 2),
    };
    Ok(PitPeople { rows, totals })
}
