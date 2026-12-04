//! «Відомість на виплату зарплати» (в касу, в банк) та виплата за нею.
//!
//! Відомість проводок не робить: вона списує борги з регістрів взаєморозрахунків.
//! Проводки з’являються під час виплати касовим ордером чи з банку.
use crate::input::{self, entry};
use crate::meta;
use crate::salary::{
    self, account, empty, enumeration, flag, get, parse_month, shown, side, sum, text, title,
    to_key, value, Record, Register, Salary, Src,
};
use crate::salary_calc as calc;
use crate::{date_ua, money};
use oblik_storage::rusqlite::{types::Value, Connection, OptionalExtension};
use oblik_storage::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

pub(crate) const CASH: &str = "ВедомостьНаВыплатуЗарплатыВКассу";
pub(crate) const BANK: &str = "ВедомостьНаВыплатуЗарплатыВБанк";
const WAYS: &str = "ВидыВыплат";
const ROUNDINGS: &str = "СпособыОкругленияПриВыплатеЗарплаты";
const SETTLEMENTS: &str = "ВзаиморасчетыССотрудниками";
const PIT: &str = "ВзаиморасчетыПоНДФЛ";
const FUNDS: &str = "ВзаиморасчетыПоВзносамВФонды";
const PAYMENT_PART: &str = "ВыплатаЗаработнойПлаты";
const ACCUMULATION: &str = "Регістр накопичення";

const REGULAR: &str = "Чергова виплата";
const ADVANCE: &str = "Аванс (за попереднім розрахунком)";
const TRANSFER: &str = "Перерахування внесків ФОТ (чергове)";

/// Чи є операція касового чи банківського документа виплатою за відомостями.
pub(crate) fn is_payout(operation: &str) -> bool {
    matches!(
        operation,
        "Виплата заробітної плати по відомостях" | "Перерахування заробітної плати"
    )
}

/// Дані відомості. Посилання задаються ключами значень, суми — текстом.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Sheet {
    /// Місяць, за який виплачують, `РРРР-ММ`.
    pub month: String,
    /// `regular` — чергова виплата, `advance` — аванс, `funds` — перерахування внесків.
    pub kind: String,
    pub organization: String,
    /// Порожній — усі підрозділи.
    pub department: String,
    pub rounding: String,
    pub rows: Vec<PayRow>,
    pub taxes: Vec<PayTax>,
    pub funds: Vec<PayFund>,
    pub warnings: Vec<String>,
    pub titles: BTreeMap<String, String>,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PayRow {
    pub person: String,
    pub employee: String,
    pub account: String,
    /// Скільки належить виплатити.
    pub due: String,
    pub amount: String,
    /// Копійки, що переносяться на наступний місяць.
    pub rounding: String,
    /// Нараховано брудними (для авансу).
    pub gross: String,
    /// «До виплати» визначає програма; інакше — як увела людина.
    pub auto: bool,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PayTax {
    pub person: String,
    pub income: String,
    /// Податковий місяць `РРРР-ММ-01 00:00:00`.
    pub period: String,
    pub base: String,
    pub tax: String,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PayFund {
    pub tax: String,
    pub article: String,
    pub amount: String,
}

fn warn(sheet: &mut Sheet, text: String) {
    if !sheet.warnings.contains(&text) {
        sheet.warnings.push(text);
    }
}

/// Рядок довідника з такою назвою.
fn named(c: &Connection, catalog: &str, name: &str) -> Result<Value> {
    let src = Src::open(c, catalog, None)?;
    let found: Option<Value> = c
        .query_row(
            &format!(
                "SELECT {} FROM t{} WHERE {} = ?1",
                src.t.sql("ID"),
                src.t.id,
                src.t.sql("Description")
            ),
            [name],
            |r| r.get(0),
        )
        .optional()?;
    found.ok_or_else(|| Error(format!("У довіднику немає значення «{name}».")))
}

/// Точність округлення в копійках і напрямок (угору).
fn rounding(c: &Connection, key: &str) -> Result<(i64, bool)> {
    if key.is_empty() {
        return Ok((1, false));
    }
    let src = Src::open(c, ROUNDINGS, None)?;
    let row = src.one(c, "ID", &value(key)?)?;
    Ok((
        src.number(&row, "Точность", 2).max(1),
        flag(&row, "ВБольшуюСторону"),
    ))
}

/// (сума до виплати, копійки на наступний місяць)
fn round(due: i64, (step, up): (i64, bool)) -> (i64, i64) {
    let mut amount = due.div_euclid(step) * step;
    if up && amount < due {
        amount += step;
    }
    (amount, due - amount)
}

/// Рухи місяця взаєморозрахунків організації на дату, без рухів самого документа.
fn movements(
    c: &Connection,
    register: &str,
    month_start: &str,
    organization: &Value,
    period: &str,
    own: &[u8],
) -> Result<(Src, Vec<Record>)> {
    let src = Src::open(c, register, Some(ACCUMULATION))?;
    let rows = src
        .rows(c, "ПериодВзаиморасчетов", &Value::Text(month_start.into()))?
        .into_iter()
        .filter(|r| {
            get(r, "Организация") == *organization
                && text(r, "Period") <= period
                && get(r, "Recorder") != Value::Blob(own.to_vec())
                && !matches!(get(r, "Active"), Value::Integer(0))
        })
        .collect();
    Ok((src, rows))
}

fn sign(row: &Record) -> i64 {
    if matches!(get(row, "RecordKind"), Value::Integer(1)) {
        -1
    } else {
        1
    }
}

/// Залишки за поєднаннями реквізитів: (значення реквізитів, суми).
fn balances(
    src: &Src,
    rows: &[Record],
    keys: &[&str],
    amounts: &[&str],
) -> Vec<(Vec<Value>, Vec<i64>)> {
    let scale = |name: &str| src.scales.get(name).copied().unwrap_or(0);
    // суми з точністю реєстру: внески зберігаються з шістьма знаками
    let mut out: Vec<(Vec<Value>, Vec<i64>)> = Vec::new();
    for row in rows {
        let key: Vec<Value> = keys.iter().map(|k| get(row, k)).collect();
        let add: Vec<i64> = amounts
            .iter()
            .map(|a| sign(row) * src.number(row, a, scale(a)))
            .collect();
        match out.iter_mut().find(|o| o.0 == key) {
            Some(o) => o.1.iter_mut().zip(add).for_each(|(a, b)| *a += b),
            None => out.push((key, add)),
        }
    }
    for (_, sums) in &mut out {
        for (sum, name) in sums.iter_mut().zip(amounts) {
            *sum = calc::ratio(*sum, 100, 10i64.pow(scale(name)));
        }
    }
    out
}

/// Фізособи з поточними кадровими даними: співробітник, підрозділ.
struct Staff {
    people: Src,
    current: Option<Src>,
}

impl Staff {
    fn open(c: &Connection) -> Result<Self> {
        let name = "ТекущиеКадровыеДанныеСотрудников";
        Ok(Staff {
            people: Src::open(c, "Сотрудники", None)?,
            current: match meta::table(c, name, None)? {
                Some(_) => Some(Src::open(c, name, None)?),
                None => None,
            },
        })
    }

    fn find(&self, c: &Connection, person: &Value) -> Result<(Value, Value)> {
        let mut found = (Value::Null, Value::Null);
        for row in self.people.rows(c, "ФизическоеЛицо", person)? {
            let employee = get(&row, "ID");
            let department = match &self.current {
                Some(current) => get(
                    &current.one(c, "Сотрудник", &employee)?,
                    "ТекущееПодразделение",
                ),
                None => Value::Null,
            };
            let working = !empty(&department);
            if empty(&found.0) || working {
                found = (employee, department);
            }
            if working {
                break;
            }
        }
        Ok(found)
    }
}

struct Context<'a> {
    month_start: String,
    period: &'a str,
    own: &'a [u8],
    organization: Value,
}

impl<'a> Context<'a> {
    fn new(c: &Connection, sheet: &mut Sheet, period: &'a str, own: &'a [u8]) -> Result<Self> {
        let m = parse_month(&sheet.month)?;
        if sheet.organization.is_empty() {
            // перша відомість у базі: підприємство — як у нарахуваннях
            for name in [CASH, BANK, salary::DOC] {
                if sheet.organization.is_empty() && meta::table(c, name, None)?.is_some() {
                    let doc = Src::open(c, name, Some("Документ"))?;
                    sheet.organization = to_key(&input::usual(c, &doc.t, "Организация")?);
                }
            }
        }
        if sheet.kind.is_empty() {
            sheet.kind = "regular".into();
        }
        Ok(Context {
            month_start: format!("{} 00:00:00", m.first),
            period,
            own,
            organization: value(&sheet.organization)?,
        })
    }
}

/// Нарахований аванс за людиною та рахунком: брудними, податки, ПДФО й внески.
struct Advance {
    salary: Salary,
    /// (людина, співробітник, рахунок, брудними)
    gross: Vec<(String, String, String, i64)>,
}

/// Розрахунок податків авансу за проведеними попередніми нарахуваннями місяця.
fn advance(c: &Connection, context: &Context) -> Result<Advance> {
    let doc = Src::open(c, salary::DOC, Some("Документ"))?;
    let part = Src::open(c, &format!("{}.Начисления", salary::DOC), None)?;
    let people = Src::open(c, "Сотрудники", None)?;
    let kinds = Src::open(c, "Начисления", Some("План видів розрахунку"))?;
    let fallback =
        account(c, "661")?.ok_or_else(|| Error("У плані рахунків немає рахунку 661.".into()))?;
    let ids: Vec<Value> = c
        .prepare(&format!(
            "SELECT {} FROM t{} WHERE {} = 1 AND {} = 1 AND {} = ?1 AND {} = ?2 AND {} <= ?3
             ORDER BY {2}",
            doc.t.sql("ID"),
            doc.t.id,
            doc.t.sql("Posted"),
            doc.t.sql("ПредварительныйРасчет"),
            doc.t.sql("МесяцНачисления"),
            doc.t.sql("Организация"),
            doc.t.sql("Date_Time"),
        ))?
        .query_map(
            (&context.month_start, &context.organization, context.period),
            |r| r.get(0),
        )?
        .collect::<std::result::Result<_, _>>()?;
    let mut out = Salary {
        month: context.month_start[..7].into(),
        organization: to_key(&context.organization),
        ..Salary::default()
    };
    let mut gross: Vec<(String, String, String, i64)> = Vec::new();
    for id in ids {
        for row in part.rows(c, "_Owner", &id)? {
            let employee = get(&row, "Сотрудник");
            let kind = get(&row, "Начисление");
            let amount = part.number(&row, "Результат", 2);
            let person = get(&people.one(c, "ID", &employee)?, "ФизическоеЛицо");
            let credit = match get(&kinds.one(c, "ID", &kind)?, "СчетУчета") {
                Value::Blob(b) if b.iter().any(|x| *x != 0) => Value::Blob(b),
                _ => Value::Blob(fallback.clone()),
            };
            out.accruals.push(salary::Accrual {
                employee: to_key(&employee),
                kind: to_key(&kind),
                department: to_key(&get(&row, "Подразделение")),
                size: shown(amount),
                result: shown(amount),
                ..salary::Accrual::default()
            });
            let key = (to_key(&person), to_key(&employee), to_key(&credit));
            match gross.iter_mut().find(|g| g.0 == key.0 && g.2 == key.2) {
                Some(g) => g.3 += amount,
                None => gross.push((key.0, key.1, key.2, amount)),
            }
        }
    }
    if !out.accruals.is_empty() {
        salary::recalculate(c, &mut out, context.period, "", context.own)?;
    }
    Ok(Advance { salary: out, gross })
}

/// Заповнює відомість боргами місяця.
pub(crate) fn fill(c: &Connection, sheet: &Sheet, period: &str, own: &[u8]) -> Result<Sheet> {
    let mut out = Sheet {
        month: sheet.month.clone(),
        kind: sheet.kind.clone(),
        organization: sheet.organization.clone(),
        department: sheet.department.clone(),
        rounding: sheet.rounding.clone(),
        ..Sheet::default()
    };
    let context = Context::new(c, &mut out, period, own)?;
    if out.rounding.is_empty() {
        let doc = Src::open(c, CASH, Some("Документ"))?;
        out.rounding = to_key(&input::usual(c, &doc.t, "Округление")?);
    }
    let staff = Staff::open(c)?;
    let department = value(&out.department)?;
    let wanted = |found: &Value| empty(&department) || *found == department;

    if out.kind == "funds" {
        let (src, rows) = movements(
            c,
            FUNDS,
            &context.month_start,
            &context.organization,
            period,
            own,
        )?;
        for (key, sums) in balances(
            &src,
            &rows,
            &["Налог", "СтатьяНалоговойДекларации"],
            &["Сумма"],
        ) {
            if sums[0] > 0 {
                out.funds.push(PayFund {
                    tax: to_key(&key[0]),
                    article: to_key(&key[1]),
                    amount: shown(sums[0]),
                });
            }
        }
    } else if out.kind == "advance" {
        let found = advance(c, &context)?;
        if found.gross.is_empty() {
            warn(
                &mut out,
                "За цей місяць немає проведеного авансового нарахування.".into(),
            );
        }
        for (person, employee, credit, gross) in &found.gross {
            let (_, own_department) = staff.find(c, &value(person)?)?;
            if !wanted(&own_department) {
                continue;
            }
            out.rows.push(PayRow {
                person: person.clone(),
                employee: employee.clone(),
                account: credit.clone(),
                gross: shown(*gross),
                auto: true,
                ..PayRow::default()
            });
        }
    } else {
        let (src, rows) = movements(
            c,
            SETTLEMENTS,
            &context.month_start,
            &context.organization,
            period,
            own,
        )?;
        for (key, sums) in balances(
            &src,
            &rows,
            &["ФизическоеЛицо", "СчетУчета"],
            &["СуммаВзаиморасчетов"],
        ) {
            if sums[0] <= 0 {
                continue;
            }
            let (employee, own_department) = staff.find(c, &key[0])?;
            if !wanted(&own_department) {
                continue;
            }
            out.rows.push(PayRow {
                person: to_key(&key[0]),
                employee: to_key(&employee),
                account: to_key(&key[1]),
                auto: true,
                ..PayRow::default()
            });
        }
    }
    let mut names = BTreeMap::new();
    for row in &out.rows {
        names.insert(
            row.person.clone(),
            title(c, &value(&row.person)?)?.to_lowercase(),
        );
    }
    out.rows
        .sort_by_cached_key(|r| (names.get(&r.person).cloned(), r.account.clone()));
    recalculate(c, &mut out, period, own)?;
    // нічого виплачувати — рядка немає
    out.rows.retain(|r| sum(&r.amount).is_ok_and(|a| a != 0));
    Ok(out)
}

/// Перераховує «до виплати», округлення й податки.
pub(crate) fn recalculate(
    c: &Connection,
    sheet: &mut Sheet,
    period: &str,
    own: &[u8],
) -> Result<()> {
    let context = Context::new(c, sheet, period, own)?;
    let step = rounding(c, &sheet.rounding)?;
    sheet.taxes.clear();
    if sheet.kind == "funds" {
        sheet.rows.clear();
        for f in &mut sheet.funds {
            f.amount = shown(sum(&f.amount)?);
        }
        return titles(c, sheet);
    }
    for (i, row) in sheet.rows.iter().enumerate() {
        if row.person.is_empty() || row.account.is_empty() {
            return Err(Error(format!(
                "Відомість, рядок {}: виберіть людину та рахунок.",
                i + 1
            )));
        }
    }
    sheet.funds.clear();

    // належне за людиною й рахунком і податки, що йдуть разом з виплатою
    let mut due: Vec<(String, String, i64)> = Vec::new();
    let mut taxes: Vec<PayTax> = Vec::new();
    let mut paid: HashSet<String> = HashSet::new();
    if sheet.kind == "advance" {
        let found = advance(c, &context)?;
        for p in &found.salary.pit {
            taxes.push(PayTax {
                person: p.person.clone(),
                income: p.income.clone(),
                period: context.month_start.clone(),
                base: p.base.clone(),
                tax: p.tax.clone(),
            });
        }
        for (person, _, credit, gross) in &found.gross {
            let mut tax = 0;
            // податки людини віднімаються від першого її рахунку
            if !due.iter().any(|d| d.0 == *person) {
                for t in taxes.iter().filter(|t| t.person == *person) {
                    tax += sum(&t.tax)?;
                }
            }
            due.push((person.clone(), credit.clone(), gross - tax));
        }
        let way = named(c, WAYS, ADVANCE)?;
        let (_, rows) = movements(
            c,
            SETTLEMENTS,
            &context.month_start,
            &context.organization,
            period,
            own,
        )?;
        paid = rows
            .iter()
            .filter(|r| get(r, "СпособВыплаты") == way && sign(r) < 0)
            .map(|r| to_key(&get(r, "ФизическоеЛицо")))
            .collect();
        for e in &found.salary.esv {
            // лише за людей цієї відомості, яким ще не платили;
            // доплата до мінімальної бази з авансом не перераховується
            if paid.contains(&e.person) || !sheet.rows.iter().any(|r| r.person == e.person) {
                continue;
            }
            let amount = sum(&e.amount)?;
            match sheet
                .funds
                .iter_mut()
                .find(|f| f.tax == e.tax && f.article == e.article)
            {
                Some(f) => f.amount = shown(sum(&f.amount)? + amount),
                None => sheet.funds.push(PayFund {
                    tax: e.tax.clone(),
                    article: e.article.clone(),
                    amount: shown(amount),
                }),
            }
        }
    } else {
        let (src, rows) = movements(
            c,
            SETTLEMENTS,
            &context.month_start,
            &context.organization,
            period,
            own,
        )?;
        for (key, sums) in balances(
            &src,
            &rows,
            &["ФизическоеЛицо", "СчетУчета"],
            &["СуммаВзаиморасчетов"],
        ) {
            due.push((to_key(&key[0]), to_key(&key[1]), sums[0]));
        }
        let (src, rows) = movements(
            c,
            PIT,
            &context.month_start,
            &context.organization,
            period,
            own,
        )?;
        for (key, sums) in balances(
            &src,
            &rows,
            &["Контрагент", "ДоходНДФЛ", "НалоговыйПериод"],
            &["Налог", "Доход"],
        ) {
            if sums[0] == 0 {
                continue;
            }
            taxes.push(PayTax {
                person: to_key(&key[0]),
                income: to_key(&key[1]),
                period: match &key[2] {
                    Value::Text(t) => t.clone(),
                    _ => context.month_start.clone(),
                },
                base: shown(sums[1]),
                tax: shown(sums[0]),
            });
        }
    }

    // (людина) → (виплачується, належить)
    let mut share: Vec<(String, i64, i64)> = Vec::new();
    let mut warnings = Vec::new();
    for row in &mut sheet.rows {
        let owed = due
            .iter()
            .find(|d| d.0 == row.person && d.1 == row.account)
            .map_or(0, |d| d.2);
        let already = paid.contains(&row.person);
        let owed = if already { 0 } else { owed };
        row.due = shown(owed);
        let amount = if row.auto {
            let (amount, rest) = round(owed.max(0), step);
            row.amount = shown(amount);
            row.rounding = shown(rest);
            amount
        } else {
            row.rounding = shown(0);
            sum(&row.amount)?
        };
        let name = title(c, &value(&row.person)?)?;
        if already {
            let text = format!("{name}: аванс за цей місяць уже виплачено.");
            warnings.push(text);
        } else if amount > owed.max(0) + step.0 - 1 {
            let owed = shown(owed);
            let text = format!("{name}: до виплати більше, ніж борг {owed}.");
            warnings.push(text);
        }
        match share.iter_mut().find(|s| s.0 == row.person) {
            Some(s) => {
                s.1 += amount + sum(&row.rounding)?;
                s.2 += owed;
            }
            None => share.push((row.person.clone(), amount + sum(&row.rounding)?, owed)),
        }
    }
    for text in warnings {
        warn(sheet, text);
    }
    // податки перераховуються пропорційно частці виплати
    for mut t in taxes {
        let Some((_, part, owed)) = share.iter().find(|s| s.0 == t.person) else {
            continue;
        };
        if *part == 0 {
            continue;
        }
        if sheet.kind == "regular" && *owed > 0 && part < owed {
            t.tax = shown(calc::ratio(sum(&t.tax)?, *part, *owed));
            t.base = shown(calc::ratio(sum(&t.base)?, *part, *owed));
        }
        sheet.taxes.push(t);
    }
    titles(c, sheet)
}

fn titles(c: &Connection, sheet: &mut Sheet) -> Result<()> {
    let mut keys = vec![
        sheet.organization.clone(),
        sheet.department.clone(),
        sheet.rounding.clone(),
    ];
    for r in &sheet.rows {
        keys.extend([r.person.clone(), r.employee.clone(), r.account.clone()]);
    }
    for t in &sheet.taxes {
        keys.extend([t.person.clone(), t.income.clone()]);
    }
    for f in &sheet.funds {
        keys.extend([f.tax.clone(), f.article.clone()]);
    }
    for k in keys {
        if !k.is_empty() && !sheet.titles.contains_key(&k) {
            let name = title(c, &value(&k)?)?;
            sheet.titles.insert(k, name);
        }
    }
    Ok(())
}

/// Записує табличні частини та рухи регістрів. Повертає реквізити шапки.
pub(crate) fn post(
    c: &Connection,
    document: &str,
    sheet: &Sheet,
    period: &str,
    id: &[u8],
) -> Result<Vec<(&'static str, Value)>> {
    let mut counted = sheet.clone();
    recalculate(c, &mut counted, period, id)?;
    let same = |a: &str, b: &str| sum(a).ok() == sum(b).ok();
    if counted.rows.len() != sheet.rows.len()
        || counted.taxes.len() != sheet.taxes.len()
        || counted.funds.len() != sheet.funds.len()
        || counted
            .rows
            .iter()
            .zip(&sheet.rows)
            .any(|(a, b)| !same(&a.amount, &b.amount))
        || counted
            .taxes
            .iter()
            .zip(&sheet.taxes)
            .any(|(a, b)| !same(&a.tax, &b.tax))
        || counted
            .funds
            .iter()
            .zip(&sheet.funds)
            .any(|(a, b)| !same(&a.amount, &b.amount))
    {
        return Err(Error(
            "Суми змінилися: натисніть «Перерахувати» та перевірте перед записом.".into(),
        ));
    }
    let sheet = counted;
    if sheet.rows.is_empty() && sheet.funds.is_empty() {
        return Err(Error("Додайте хоча б один рядок.".into()));
    }
    let context_month = parse_month(&sheet.month)?;
    let month_start = format!("{} 00:00:00", context_month.first);
    let next_month = if context_month.month == 12 {
        format!("{:04}-01-01 00:00:00", context_month.year + 1)
    } else {
        format!(
            "{:04}-{:02}-01 00:00:00",
            context_month.year,
            context_month.month + 1
        )
    };
    let organization = value(&sheet.organization)?;
    let way = named(
        c,
        WAYS,
        match sheet.kind.as_str() {
            "advance" => ADVANCE,
            "funds" => TRANSFER,
            _ => REGULAR,
        },
    )?;
    let doc = Value::Blob(id.to_vec());
    let line = |i: usize| Value::Integer(i as i64 + 1);
    let part = |name: &str| meta::table(c, &format!("{document}.{name}"), None);
    let number = |name: &str| Src::open(c, &format!("{document}.{name}"), None);

    // табличні частини
    let mut persons: Vec<(String, i64)> = Vec::new();
    let mut total = 0;
    for row in &sheet.rows {
        let amount = sum(&row.amount)?;
        if amount < 0 {
            return Err(Error("Сума до виплати не може бути від’ємною.".into()));
        }
        total += amount;
        match persons.iter_mut().find(|p| p.0 == row.person) {
            Some(p) => p.1 += amount,
            None => persons.push((row.person.clone(), amount)),
        }
    }
    if !sheet.rows.is_empty() {
        let pay = number("Зарплата")?;
        for (i, (person, amount)) in persons.iter().enumerate() {
            pay.t.insert(
                c,
                vec![
                    ("_Owner", doc.clone()),
                    ("LineNo", line(i)),
                    ("ФизическоеЛицо", value(person)?),
                    ("КВыплате", pay.store("КВыплате", *amount, 2)),
                    ("Авторасчет", Value::Integer(0)),
                ],
            )?;
        }
        let detail = number("ЗарплатаПодробно")?;
        for (i, row) in sheet.rows.iter().enumerate() {
            detail.t.insert(
                c,
                vec![
                    ("_Owner", doc.clone()),
                    ("LineNo", line(i)),
                    ("ФизическоеЛицо", value(&row.person)?),
                    ("Сотрудник", value(&row.employee)?),
                    ("ПериодВзаиморасчетов", Value::Text(month_start.clone())),
                    ("СчетУчета", value(&row.account)?),
                    ("КВыплате", detail.store("КВыплате", sum(&row.amount)?, 2)),
                    (
                        "СуммаГрязными",
                        detail.store("СуммаГрязными", sum(&row.gross)?, 2),
                    ),
                    (
                        "СуммаОкругления",
                        detail.store("СуммаОкругления", sum(&row.rounding)?, 2),
                    ),
                ],
            )?;
        }
        if let Some(people) = part("ФизическиеЛица")? {
            for (i, (person, _)) in persons.iter().enumerate() {
                people.insert(
                    c,
                    vec![
                        ("_Owner", doc.clone()),
                        ("LineNo", line(i)),
                        ("ФизическоеЛицо", value(person)?),
                    ],
                )?;
            }
        }
    }
    if !sheet.taxes.is_empty() {
        let taxes = number("НДФЛ")?;
        for (i, t) in sheet.taxes.iter().enumerate() {
            taxes.t.insert(
                c,
                vec![
                    ("_Owner", doc.clone()),
                    ("LineNo", line(i)),
                    ("Контрагент", value(&t.person)?),
                    ("ПериодВзаиморасчетов", Value::Text(month_start.clone())),
                    ("НалоговыйПериод", Value::Text(t.period.clone())),
                    ("ДоходНДФЛ", value(&t.income)?),
                    ("Доход", taxes.store("Доход", sum(&t.base)?, 2)),
                    ("Налог", taxes.store("Налог", sum(&t.tax)?, 2)),
                ],
            )?;
        }
    }
    if !sheet.funds.is_empty() {
        let funds = number("ВзносыФОТ")?;
        for (i, f) in sheet.funds.iter().enumerate() {
            funds.t.insert(
                c,
                vec![
                    ("_Owner", doc.clone()),
                    ("LineNo", line(i)),
                    ("Налог", value(&f.tax)?),
                    ("СтатьяНалоговойДекларации", value(&f.article)?),
                    ("ПериодВзаиморасчетов", Value::Text(month_start.clone())),
                    ("Сумма", funds.store("Сумма", sum(&f.amount)?, 2)),
                ],
            )?;
        }
    }

    // регістри
    if !sheet.rows.is_empty() {
        let mut settlements = Register::open(c, SETTLEMENTS, ACCUMULATION)?;
        let paid = enumeration(c, &settlements.src, "КодОперации", "Виплата")?;
        let carried = enumeration(
            c,
            &settlements.src,
            "КодОперации",
            "Перенесення копійок на наступний місяць",
        )?;
        let reference = Value::Blob(id.to_vec());
        for row in &sheet.rows {
            let (amount, rest) = (sum(&row.amount)?, sum(&row.rounding)?);
            let mut add = |kind: i64, month: &str, amount: i64, code: &Value| -> Result<()> {
                if amount == 0 {
                    return Ok(());
                }
                let stored = settlements.src.store("СуммаВзаиморасчетов", amount, 2);
                let values = vec![
                    ("RecordKind", Value::Integer(kind)),
                    ("ФизическоеЛицо", value(&row.person)?),
                    ("СчетУчета", value(&row.account)?),
                    ("ПериодВзаиморасчетов", Value::Text(month.into())),
                    ("СуммаВзаиморасчетов", stored),
                    ("Ведомость", reference.clone()),
                    ("КодОперации", code.clone()),
                    ("СпособВыплаты", way.clone()),
                ];
                settlements.add(c, period, id, &organization, values)
            };
            add(1, &month_start, amount, &paid)?;
            add(0, &month_start, -rest, &carried)?;
            add(0, &next_month, rest, &carried)?;
        }
    }
    if !sheet.taxes.is_empty() {
        let mut register = Register::open(c, PIT, ACCUMULATION)?;
        for t in &sheet.taxes {
            let values = vec![
                ("RecordKind", Value::Integer(1)),
                ("Контрагент", value(&t.person)?),
                ("ПериодВзаиморасчетов", Value::Text(month_start.clone())),
                ("НалоговыйПериод", Value::Text(t.period.clone())),
                ("ДоходНДФЛ", value(&t.income)?),
                ("Налог", register.src.store("Налог", sum(&t.tax)?, 2)),
                ("Доход", register.src.store("Доход", sum(&t.base)?, 2)),
            ];
            register.add(c, period, id, &organization, values)?;
        }
    }
    if !sheet.funds.is_empty() {
        let mut register = Register::open(c, FUNDS, ACCUMULATION)?;
        for f in &sheet.funds {
            let values = vec![
                ("RecordKind", Value::Integer(1)),
                ("Налог", value(&f.tax)?),
                ("СтатьяНалоговойДекларации", value(&f.article)?),
                ("ПериодВзаиморасчетов", Value::Text(month_start.clone())),
                ("Сумма", register.src.store("Сумма", sum(&f.amount)?, 2)),
            ];
            register.add(c, period, id, &organization, values)?;
        }
    }

    let head = Src::open(c, document, Some("Документ"))?;
    let mut names = Vec::new();
    for (person, _) in &persons {
        names.push(title(c, &value(person)?)?);
    }
    Ok(vec![
        ("ПериодРегистрации", Value::Text(month_start)),
        ("Организация", organization),
        ("Подразделение", value(&sheet.department)?),
        ("СпособВыплаты", way),
        ("Округление", value(&sheet.rounding)?),
        ("СуммаПоДокументу", head.store("СуммаПоДокументу", total, 2)),
        ("Ответственный", input::usual(c, &head.t, "Ответственный")?),
        (
            "КраткийСоставДокумента",
            Value::Text(names.join(", ").chars().take(100).collect()),
        ),
        ("ВводНачальныхДанных", Value::Integer(0)),
    ])
}

// ----- виплата -----

/// Виплата за відомостями касовим ордером чи з банку.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Payout {
    /// Ключі відомостей, що виплачуються.
    pub sheets: Vec<String>,
    /// Рахунок грошей (ідентифікатор рахунку).
    pub account: String,
    pub bank_account: String,
    /// Стаття руху грошових коштів.
    pub article: String,
    pub titles: BTreeMap<String, String>,
}

#[derive(Debug, Serialize)]
pub struct Unpaid {
    pub value: String,
    pub title: String,
    pub amount: String,
}

/// Види відомостей і виплат: каса платить за касовими, банк — за банківськими.
fn source(document: &str) -> &'static str {
    if document == "РасходныйКассовыйОрдер" {
        CASH
    } else {
        BANK
    }
}

/// Скільки за відомістю вже виплачено іншими документами.
fn paid_out(c: &Connection, document: &str, sheet: &Value, own: &[u8]) -> Result<i64> {
    let part = Src::open(c, &format!("{document}.{PAYMENT_PART}"), None)?;
    let head = Src::open(c, document, Some("Документ"))?;
    let mut total = 0;
    for row in part.rows(c, "Ведомость", sheet)? {
        let owner = get(&row, "_Owner");
        if owner == Value::Blob(own.to_vec()) {
            continue;
        }
        let order = head.one(c, "ID", &owner)?;
        if flag(&order, "Posted") {
            total += part.number(&row, "СуммаКВыплате", 2);
        }
    }
    Ok(total)
}

/// Проведені відомості, за якими ще є що платити, від найновіших.
pub(crate) fn unpaid(c: &Connection, document: &str, own: &[u8]) -> Result<Vec<Unpaid>> {
    const LIMIT: usize = 60;
    let head = Src::open(c, source(document), Some("Документ"))?;
    let (key, number, date, total, posted) = (
        head.t.sql("ID"),
        head.t.sql("Number"),
        head.t.sql("Date_Time"),
        head.t.sql("СуммаПоДокументу"),
        head.t.sql("Posted"),
    );
    let found: Vec<(Vec<u8>, String, String, i64)> = c
        .prepare(&format!(
            "SELECT {key}, ifnull({number}, ''), {date}, {total} FROM t{}
             WHERE {posted} = 1 AND {total} <> 0 ORDER BY {date} DESC LIMIT 300",
            head.t.id,
        ))?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<std::result::Result<_, _>>()?;
    let scale = head.scales.get("СуммаПоДокументу").copied().unwrap_or(0);
    let mut out = Vec::new();
    for (id, number, date, raw) in found {
        let value = Value::Blob(id);
        let rest = calc::ratio(raw, 100, 10i64.pow(scale)) - paid_out(c, document, &value, own)?;
        if rest > 0 {
            out.push(Unpaid {
                value: to_key(&value),
                title: format!(
                    "№{} від {}",
                    number.trim(),
                    date_ua(&date[..10.min(date.len())])
                ),
                amount: money(rest),
            });
        }
        if out.len() == LIMIT {
            break;
        }
    }
    Ok(out)
}

/// Проводки виплати та реквізити шапки касового чи банківського документа.
#[allow(clippy::too_many_arguments)]
pub(crate) fn pay(
    c: &Connection,
    document: &str,
    payout: &Payout,
    period: &str,
    id: &[u8],
    organization: &Value,
) -> Result<Vec<(&'static str, Value)>> {
    if payout.sheets.is_empty() {
        return Err(Error("Виберіть відомість на виплату.".into()));
    }
    let cash = crate::unhex(&payout.account)
        .ok()
        .filter(|a| !a.is_empty())
        .ok_or_else(|| Error("У кожному рядку потрібні рахунки.".into()))?;
    let detail = Src::open(c, &format!("{}.ЗарплатаПодробно", source(document)), None)?;
    let head = Src::open(c, source(document), Some("Документ"))?;
    let part = Src::open(c, &format!("{document}.{PAYMENT_PART}"), None)?;
    let doc = Value::Blob(id.to_vec());
    let money_side = side(
        c,
        &cash,
        &[value(&payout.bank_account)?, value(&payout.article)?],
    )?;
    let (mut total, mut line, mut number) = (0, 0, 0i64);
    let mut first = Value::Null;
    for key in &payout.sheets {
        let sheet = value(key)?;
        let row = head.one(c, "ID", &sheet)?;
        if row.is_empty() || !flag(&row, "Posted") {
            return Err(Error("Відомість не знайдена або не проведена.".into()));
        }
        let name = title(c, &sheet)?;
        if paid_out(c, document, &sheet, id)? > 0 {
            return Err(Error(format!("«{name}» уже виплачена.")));
        }
        if empty(&first) {
            first = sheet.clone();
        }
        // (рахунок обліку) → сума за відомістю
        let mut accounts: Vec<(Vec<u8>, i64)> = Vec::new();
        for r in detail.rows(c, "_Owner", &sheet)? {
            let amount = detail.number(&r, "КВыплате", 2);
            let Value::Blob(debt) = get(&r, "СчетУчета") else {
                continue;
            };
            if amount == 0 {
                continue;
            }
            line += 1;
            total += amount;
            let person = get(&r, "ФизическоеЛицо");
            entry(
                c,
                period,
                id,
                line,
                &side(c, &debt, std::slice::from_ref(&person))?,
                &money_side,
                amount,
                organization,
                "Виплата зарплати",
            )?;
            match accounts.iter_mut().find(|a| a.0 == debt) {
                Some(a) => a.1 += amount,
                None => accounts.push((debt, amount)),
            }
        }
        for (debt, amount) in accounts {
            number += 1;
            part.t.insert(
                c,
                vec![
                    ("_Owner", doc.clone()),
                    ("LineNo", Value::Integer(number)),
                    ("Ведомость", sheet.clone()),
                    ("СуммаКВыплате", part.store("СуммаКВыплате", amount, 2)),
                    ("СчетУчета", Value::Blob(debt)),
                ],
            )?;
        }
    }
    if total == 0 {
        return Err(Error(
            "За вибраними відомостями нема чого виплачувати.".into(),
        ));
    }
    let order = Src::open(c, document, Some("Документ"))?;
    Ok(vec![
        ("СуммаДокумента", order.store("СуммаДокумента", total, 2)),
        ("СчетОрганизации", value(&payout.bank_account)?),
        ("СтатьяДвиженияДенежныхСредств", value(&payout.article)?),
        ("ДокументОснование", first),
    ])
}

/// Звичні рахунок грошей і аналітика з останньої виплати за відомостями.
pub(crate) fn usual_payout(c: &Connection, document: &str) -> Result<Payout> {
    let mut out = Payout::default();
    let part = Src::open(c, &format!("{document}.{PAYMENT_PART}"), None)?;
    let head = Src::open(c, document, Some("Документ"))?;
    let cash_field = if document == "РасходныйКассовыйОрдер" {
        "СчетКасса"
    } else {
        "СчетБанк"
    };
    let found: Option<(Value, Value, Value)> = c
        .query_row(
            &format!(
                "SELECT {}, {}, {} FROM t{} WHERE {} IN (SELECT {} FROM t{}) ORDER BY {} DESC LIMIT 1",
                head.t.sql(cash_field),
                head.t.sql("СчетОрганизации"),
                head.t.sql("СтатьяДвиженияДенежныхСредств"),
                head.t.id,
                head.t.sql("ID"),
                part.t.sql("_Owner"),
                part.t.id,
                head.t.sql("Date_Time"),
            ),
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    if let Some((cash, bank, article)) = found {
        if let Value::Blob(cash) = &cash {
            out.account = crate::hex(cash);
        }
        out.bank_account = to_key(&bank);
        out.article = to_key(&article);
    }
    if out.account.is_empty() {
        let code = if document == "РасходныйКассовыйОрдер" {
            "301"
        } else {
            "311"
        };
        if let Some(id) = account(c, code)? {
            out.account = crate::hex(&id);
        }
    }
    payout_titles(c, &mut out)?;
    Ok(out)
}

pub(crate) fn payout_titles(c: &Connection, payout: &mut Payout) -> Result<()> {
    let mut keys = payout.sheets.clone();
    keys.extend([payout.bank_account.clone(), payout.article.clone()]);
    for k in keys {
        if !k.is_empty() {
            let name = title(c, &value(&k)?)?;
            payout.titles.insert(k, name);
        }
    }
    Ok(())
}
