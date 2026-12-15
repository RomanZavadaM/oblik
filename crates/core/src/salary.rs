//! «Нарахування зарплати»: заповнення з даних бази, розрахунок і проведення.
//!
//! Усе рахується під час «Заповнити» та «Перерахувати»; проведення лише записує
//! показане. Ставки, пороги й рахунки беруться з бази за датою дії.
use crate::calendar::{self, Day, Martial};
use crate::input::{self, entry, parse_scaled, Posting, Side};
use crate::meta::{self, Table};
use crate::orders;
use crate::salary_calc::{self as calc, Method, Time};
use crate::surcharge;
use crate::timesheet;
use crate::{hex, key, presentation, scaled, unkey};
use oblik_storage::rusqlite::{types::Value, Connection, OptionalExtension};
use oblik_storage::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

pub(crate) const DOC: &str = "НачислениеЗарплаты";
const KINDS: &str = "План видів розрахунку";

/// Дані документа. Посилання задаються ключами значень, суми — текстом.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Salary {
    /// Місяць нарахування `РРРР-ММ`.
    pub month: String,
    /// Аванс: лише оплата за час, без податків і проводок.
    pub preliminary: bool,
    pub organization: String,
    /// Порожній — усі підрозділи.
    pub department: String,
    /// Норма місяця; 0 — визначити за законом.
    pub norm_days: i64,
    pub norm_hours: i64,
    pub accruals: Vec<Accrual>,
    pub deductions: Vec<Deduction>,
    pub pit: Vec<Pit>,
    pub esv: Vec<EsvRow>,
    pub warnings: Vec<String>,
    /// Назви вибраних значень за їхніми ключами; лише для показу.
    pub titles: BTreeMap<String, String>,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Accrual {
    pub employee: String,
    pub department: String,
    pub position: String,
    pub kind: String,
    pub from: String,
    pub to: String,
    pub size: String,
    pub result: String,
    pub days: i64,
    pub hours: i64,
    /// Рахується програмою; інакше сума — така, як ввела людина.
    pub auto: bool,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Deduction {
    pub employee: String,
    pub department: String,
    pub kind: String,
    pub result: String,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Pit {
    pub person: String,
    /// Вид доходу (для військового збору — його вид).
    pub income: String,
    pub base: String,
    pub tax: String,
    /// Вид податкової пільги та кількість; порожньо — без пільги.
    pub benefit: String,
    pub benefit_count: i64,
    pub benefit_sum: String,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct EsvRow {
    pub person: String,
    /// Вид нарахування ЄСВ (основна зарплата, лікарняні).
    pub kind: String,
    pub category: String,
    pub tax: String,
    pub article: String,
    pub income: String,
    pub base: String,
    pub top_up: String,
    pub amount: String,
    pub top_up_amount: String,
    pub rate: String,
    pub limit: String,
    pub minimum: String,
}

fn warn(salary: &mut Salary, text: String) {
    if !salary.warnings.contains(&text) {
        salary.warnings.push(text);
    }
}

/// Таблиця бази з точністю її числових реквізитів.
pub(crate) struct Src {
    pub(crate) t: Table,
    pub(crate) scales: HashMap<String, u32>,
}

pub(crate) type Record = HashMap<String, Value>;

impl Src {
    pub(crate) fn open(c: &Connection, name: &str, kind: Option<&str>) -> Result<Self> {
        let t = meta::table(c, name, kind)?
            .ok_or_else(|| Error(format!("У базі немає таблиці {name}.")))?;
        let scales = c
            .prepare_cached("SELECT name, scale FROM src_column WHERE table_id = ?1")?
            .query_map([t.id], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<std::result::Result<_, _>>()?;
        Ok(Src { t, scales })
    }

    /// Число реквізиту з `scale` знаками.
    pub(crate) fn number(&self, row: &Record, name: &str, scale: u32) -> i64 {
        let own = self.scales.get(name).copied().unwrap_or(0);
        let raw = match row.get(name) {
            Some(Value::Integer(i)) => *i,
            Some(Value::Real(f)) => f.round() as i64,
            _ => 0,
        };
        rescale(raw, own, scale)
    }

    /// Значення для запису числа, заданого з `scale` знаками.
    pub(crate) fn store(&self, name: &str, value: i64, scale: u32) -> Value {
        let own = self.scales.get(name).copied().unwrap_or(0);
        Value::Integer(rescale(value, scale, own))
    }

    pub(crate) fn rows(&self, c: &Connection, name: &str, value: &Value) -> Result<Vec<Record>> {
        self.t.index(c, name)?;
        self.t.rows(c, name, value)
    }

    pub(crate) fn one(&self, c: &Connection, name: &str, value: &Value) -> Result<Record> {
        Ok(self
            .rows(c, name, value)?
            .into_iter()
            .next()
            .unwrap_or_default())
    }

    /// Останній за датою дії не пізніше `date` рядок, де реквізит дорівнює значенню.
    pub(crate) fn latest(
        &self,
        c: &Connection,
        name: &str,
        value: &Value,
        date: &str,
        also: impl Fn(&Record) -> bool,
    ) -> Result<Option<Record>> {
        Ok(self
            .rows(c, name, value)?
            .into_iter()
            .filter(|r| text(r, "Period") <= date && also(r))
            .max_by(|a, b| text(a, "Period").cmp(text(b, "Period"))))
    }
}

pub(crate) fn rescale(value: i64, from: u32, to: u32) -> i64 {
    if to >= from {
        value * 10i64.pow(to - from)
    } else {
        calc::ratio(value, 1, 10i64.pow(from - to))
    }
}

pub(crate) fn get(row: &Record, name: &str) -> Value {
    row.get(name).cloned().unwrap_or(Value::Null)
}

pub(crate) fn text<'a>(row: &'a Record, name: &str) -> &'a str {
    match row.get(name) {
        Some(Value::Text(t)) => t,
        _ => "",
    }
}

pub(crate) fn flag(row: &Record, name: &str) -> bool {
    matches!(row.get(name), Some(Value::Integer(1)))
}

pub(crate) fn empty(v: &Value) -> bool {
    match v {
        Value::Null => true,
        Value::Blob(b) => b.iter().all(|x| *x == 0),
        _ => false,
    }
}

pub(crate) fn title(c: &Connection, v: &Value) -> Result<String> {
    match v {
        Value::Blob(b) if !empty(v) => presentation(c, b),
        _ => Ok(String::new()),
    }
}

pub(crate) fn to_key(v: &Value) -> String {
    if empty(v) {
        String::new()
    } else {
        key(v.into())
    }
}

pub(crate) fn value(k: &str) -> Result<Value> {
    if k.is_empty() {
        Ok(Value::Null)
    } else {
        unkey(k)
    }
}

pub(crate) fn sum(text: &str) -> Result<i64> {
    parse_scaled(text, 2)
}

pub(crate) fn shown(v: i64) -> String {
    scaled(v, 2)
}

/// Довідкові дані, потрібні розрахунку.
struct Data {
    accrual_kinds: Src,
    income_kinds: Src,
    people: Src,
    staff: Src,
    rates: Src,
}

impl Data {
    fn open(c: &Connection) -> Result<Self> {
        Ok(Data {
            accrual_kinds: Src::open(c, "Начисления", Some(KINDS))?,
            income_kinds: Src::open(c, "ВидыДоходовНДФЛ", None)?,
            people: Src::open(c, "Сотрудники", None)?,
            staff: Src::open(c, "ТекущаяТарифнаяСтавкаСотрудников", None)?,
            rates: Src::open(c, "СтавкиНДФЛ", None)?,
        })
    }

    fn kind(&self, c: &Connection, kind: &Value) -> Result<Record> {
        self.accrual_kinds.one(c, "ID", kind)
    }

    fn person(&self, c: &Connection, employee: &Value) -> Result<Value> {
        Ok(get(&self.people.one(c, "ID", employee)?, "ФизическоеЛицо"))
    }

    /// Ставка ПДФО чи збору за видом ставки на дату, у десятитисячних.
    fn rate(&self, c: &Connection, kind: &Value, date: &str) -> Result<i64> {
        match self.rates.latest(c, "ВидСтавки", kind, date, |_| true)? {
            Some(r) => Ok(self.rates.number(&r, "Ставка", 4)),
            None => {
                let name = title(c, kind)?;
                Err(Error(format!("У базі немає ставки податку «{name}».")))
            }
        }
    }
}

fn method(name: &str) -> Option<Method> {
    Some(match name {
        "По місячній тарифній ставці" => Method::Monthly,
        "По місячній тарифній ставці по годинах" => {
            Method::MonthlyHours
        }
        "По денній тарифній ставці" => Method::Daily,
        "По годинній тарифній ставці" => Method::Hourly,
        "Фіксованою сумою" => Method::Fixed,
        _ => return None,
    })
}

pub(crate) struct Month {
    pub(crate) year: i32,
    pub(crate) month: u32,
    pub(crate) first: String,
    pub(crate) last: String,
    pub(crate) days: u32,
}

pub(crate) fn parse_month(text: &str) -> Result<Month> {
    let bad = || Error("Вкажіть місяць нарахування.".into());
    let (y, m) = text.split_once('-').ok_or_else(bad)?;
    let year: i32 = y.parse().map_err(|_| bad())?;
    let month: u32 = m.parse().map_err(|_| bad())?;
    if !(1..=12).contains(&month) || !(1990..=2099).contains(&year) {
        return Err(bad());
    }
    let days = calendar::days_in_month(year, month);
    Ok(Month {
        year,
        month,
        first: calendar::date(year, month, 1),
        last: calendar::date(year, month, days),
        days,
    })
}

fn setting(c: &Connection, name: &str) -> Result<Option<String>> {
    Ok(
        c.query_row("SELECT value FROM settings WHERE key = ?1", [name], |r| {
            r.get(0)
        })
        .optional()?,
    )
}

pub(crate) fn martial(c: &Connection) -> Result<Martial> {
    let mut out = Martial::default();
    if let Some(from) = setting(c, "martial_from")? {
        out.from = from;
    }
    if let Some(to) = setting(c, "martial_to")? {
        out.to = to;
    }
    Ok(out)
}

/// Дні місяця за законом; `None` — для цього року правил немає.
fn law_days(c: &Connection, m: &Month) -> Result<Option<Vec<Day>>> {
    Ok(calendar::month(m.year, m.month, &martial(c)?))
}

/// Норма місяця за графіком організації, що збережений у базі: (графік, днів).
fn schedule_norm(c: &Connection, organization: &Value, m: &Month) -> Result<Option<(String, i64)>> {
    let (Some(orgs), Some(days)) = (
        meta::table(c, "Организации", None)?,
        meta::table(c, "КалендарныеГрафики", None)?,
    ) else {
        return Ok(None);
    };
    let Some(row) = orgs.rows(c, "ID", organization)?.into_iter().next() else {
        return Ok(None);
    };
    let schedule = get(&row, "ГрафикРаботы");
    if empty(&schedule) || days.column("Календарь").is_none() {
        return Ok(None);
    }
    days.index(c, "Календарь")?;
    let count: i64 = c.query_row(
        &format!(
            "SELECT count(*) FROM t{} WHERE {} = ?1 AND {} >= ?2 AND {} <= ?3 AND {} = 1",
            days.id,
            days.sql("Календарь"),
            days.sql("ДатаГрафика"),
            days.sql("ДатаГрафика"),
            days.sql("ДеньВключенВГрафик"),
        ),
        (&schedule, &m.first, format!("{} 23:59:59", m.last)),
        |r| r.get(0),
    )?;
    Ok((count > 0).then_some((title(c, &schedule)?, count)))
}

/// Норма місяця: задана людиною або за законом.
fn norm(c: &Connection, salary: &mut Salary, m: &Month) -> Result<()> {
    let law = law_days(c, m)?.map(|d| calendar::worked(&d, 1, m.days));
    if salary.norm_days == 0 {
        let (days, hours) = law.ok_or_else(|| {
            Error("Для цього року немає правил календаря: вкажіть норму днів і годин.".into())
        })?;
        salary.norm_days = i64::from(days);
        salary.norm_hours = i64::from(hours);
    }
    if salary.norm_hours == 0 {
        salary.norm_hours = salary.norm_days * 8;
    }
    if let Some((days, _)) = law {
        if i64::from(days) != salary.norm_days {
            let text = format!(
                "Норма в документі — {} дн., за законом — {days} дн.",
                salary.norm_days
            );
            warn(salary, text);
        }
    }
    let organization = value(&salary.organization)?;
    if let Some((name, days)) = schedule_norm(c, &organization, m)? {
        if days != salary.norm_days {
            let text = format!(
                "За графіком «{name}» у базі норма {days} дн., у документі — {}.",
                salary.norm_days
            );
            warn(salary, text);
        }
    }
    Ok(())
}

/// Документи нарахування до цього: пізніші в розрахунок не беруться.
struct Before {
    docs: Option<Table>,
    period: String,
    number: String,
    own: Vec<u8>,
}

impl Before {
    /// `number` порожній — новий документ: усі документи того ж часу раніші.
    fn new(c: &Connection, period: &str, number: &str, own: &[u8]) -> Result<Self> {
        Ok(Before {
            docs: meta::table(c, DOC, Some("Документ"))?,
            period: period.into(),
            number: number.trim().into(),
            own: own.to_vec(),
        })
    }

    /// Чи враховувати рух: його документ інший і не пізніший за цей.
    fn counts(&self, c: &Connection, row: &Record) -> Result<bool> {
        let Value::Blob(recorder) = get(row, "Recorder") else {
            return Ok(true);
        };
        if recorder == self.own {
            return Ok(false);
        }
        let Some(docs) = &self.docs else {
            return Ok(true);
        };
        docs.index(c, "ID")?;
        let found: Option<(String, String)> = c
            .query_row(
                &format!(
                    "SELECT {}, ifnull({}, '') FROM t{} WHERE {} = ?1",
                    docs.sql("Date_Time"),
                    docs.sql("Number"),
                    docs.id,
                    docs.sql("ID")
                ),
                [&recorder],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        Ok(found.is_none_or(|(date, number)| {
            date < self.period
                || (date == self.period
                    && (self.number.is_empty() || number.trim() < self.number.as_str()))
        }))
    }

    fn rows(
        &self,
        c: &Connection,
        register: &Src,
        name: &str,
        v: &Value,
        keep: impl Fn(&Record) -> bool,
    ) -> Result<Vec<Record>> {
        let mut out = Vec::new();
        for row in register.rows(c, name, v)? {
            if keep(&row) && self.counts(c, &row)? {
                out.push(row);
            }
        }
        Ok(out)
    }
}

/// Останнє нарахування за час у попередніх документах: вид і розмір.
fn previous_kind(
    c: &Connection,
    data: &Data,
    part: &Src,
    employee: &Value,
    before: &str,
) -> Result<Option<(Value, i64)>> {
    let Some(docs) = &meta::table(c, DOC, Some("Документ"))? else {
        return Ok(None);
    };
    docs.index(c, "ID")?;
    let mut best: Option<(String, Value, i64)> = None;
    for row in part.rows(c, "Сотрудник", employee)? {
        let kind = get(&row, "Начисление");
        let name = title(c, &get(&data.kind(c, &kind)?, "СпособРасчета"))?;
        if matches!(method(&name), None | Some(Method::Fixed)) {
            continue;
        }
        let date: Option<String> = c
            .query_row(
                &format!(
                    "SELECT {} FROM t{} WHERE {} = ?1 AND {} = 1",
                    docs.sql("Date_Time"),
                    docs.id,
                    docs.sql("ID"),
                    docs.sql("Posted")
                ),
                [get(&row, "_Owner")],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(date) = date {
            if date.as_str() < before && best.as_ref().is_none_or(|b| date >= b.0) {
                best = Some((date, kind, part.number(&row, "Размер", 2)));
            }
        }
    }
    Ok(best.map(|(_, kind, size)| (kind, size)))
}

/// Вид нарахування за час за замовчуванням.
fn default_kind(c: &Connection, data: &Data) -> Result<Value> {
    let part = Src::open(c, &format!("{DOC}.Начисления"), None)?;
    let found: Vec<Value> = c
        .prepare(&format!(
            "SELECT {0} FROM t{1} GROUP BY {0} ORDER BY count(*) DESC",
            part.t.sql("Начисление"),
            part.t.id
        ))?
        .query_map([], |r| r.get(0))?
        .collect::<std::result::Result<_, _>>()?;
    for kind in found {
        let name = title(c, &get(&data.kind(c, &kind)?, "СпособРасчета"))?;
        if !matches!(method(&name), None | Some(Method::Fixed)) {
            return Ok(kind);
        }
    }
    Err(Error(
        "У базі немає виду нарахування за відпрацьований час.".into(),
    ))
}

/// Заповнює документ працівниками місяця та рахує його.
pub(crate) fn fill(
    c: &Connection,
    salary: &Salary,
    period: &str,
    number: &str,
    own: &[u8],
) -> Result<Salary> {
    let m = parse_month(&salary.month)?;
    let mut out = Salary {
        month: salary.month.clone(),
        preliminary: salary.preliminary,
        organization: salary.organization.clone(),
        department: salary.department.clone(),
        norm_days: salary.norm_days,
        norm_hours: salary.norm_hours,
        // введене людиною лишається
        accruals: salary
            .accruals
            .iter()
            .filter(|a| !a.auto)
            .cloned()
            .collect(),
        deductions: salary.deductions.clone(),
        pit: salary.pit.clone(),
        ..Salary::default()
    };
    let document = Src::open(c, DOC, Some("Документ"))?;
    if out.organization.is_empty() {
        out.organization = to_key(&input::usual(c, &document.t, "Организация")?);
    }
    norm(c, &mut out, &m)?;
    let data = Data::open(c)?;
    let current = Src::open(c, "ТекущиеКадровыеДанныеСотрудников", None)?;
    let part = Src::open(c, &format!("{DOC}.Начисления"), None)?;
    let accrued = Src::open(c, "НачисленияУдержанияПоСотрудникам", None)?;
    let before = Before::new(c, period, number, own)?;
    let organization = value(&out.organization)?;
    let department = value(&out.department)?;
    let days = law_days(c, &m)?;
    let fallback = default_kind(c, &data)?;
    let month_start = format!("{} 00:00:00", m.first);

    let mut staff = current.rows(c, "ГоловнаяОрганизация", &organization)?;
    let mut names = HashMap::new();
    for row in &staff {
        let employee = get(row, "Сотрудник");
        names.insert(to_key(&employee), title(c, &employee)?.to_lowercase());
    }
    staff.sort_by_cached_key(|r| names.get(&to_key(&get(r, "Сотрудник"))).cloned());
    let dismissals = orders::dismissed(c)?;
    let moves = crate::moves::Moves::read(c)?;

    for row in staff {
        let employee = get(&row, "Сотрудник");
        let hired = text(&row, "ДатаПриема").get(..10).unwrap_or("");
        let fired = text(&row, "ДатаУвольнения").get(..10).unwrap_or("");
        let fired = if fired < "1900" { "" } else { fired };
        let order = match &employee {
            Value::Blob(id) => dismissals.get(id),
            _ => None,
        };
        let fired = match order {
            Some(date) if fired.is_empty() || date.as_str() < fired => date.as_str(),
            _ => fired,
        };
        let end = if out.preliminary {
            calendar::date(m.year, m.month, 15)
        } else {
            m.last.clone()
        };
        if hired < "1900" || hired > end.as_str() || (!fired.is_empty() && fired < m.first.as_str())
        {
            continue;
        }
        let from = hired.max(m.first.as_str()).to_string();
        let to = if fired.is_empty() {
            end.clone()
        } else {
            fired.min(end.as_str()).to_string()
        };
        let previous = previous_kind(c, &data, &part, &employee, period)?;
        let kind = previous
            .as_ref()
            .map_or_else(|| fallback.clone(), |p| p.0.clone());
        // виправлений людиною рядок заповнення не дублює
        let (employee_key, kind_key) = (to_key(&employee), to_key(&kind));
        if out
            .accruals
            .iter()
            .any(|a| a.employee == employee_key && a.kind == kind_key)
        {
            continue;
        }
        let name = title(c, &employee)?;
        let already = before.rows(c, &accrued, "Сотрудник", &employee, |r| {
            text(r, "ПериодДействия") == month_start && get(r, "НачислениеУдержание") == kind
        })?;
        let already: i64 = already.iter().map(|r| accrued.number(r, "Сумма", 2)).sum();
        if already != 0 {
            warn(
                &mut out,
                format!("{name}: за цей місяць уже нараховано, рядок не заповнено."),
            );
            continue;
        }
        // та сама людина: у даних 1С місяць інколи нараховано на її давно закритий запис
        let person = data.person(c, &employee)?;
        let mut elsewhere = false;
        if !empty(&person) {
            for record in data.people.rows(c, "ФизическоеЛицо", &person)? {
                let id = get(&record, "ID");
                let other = current.one(c, "Сотрудник", &id)?;
                let left = text(&other, "ДатаУвольнения").get(..10).unwrap_or("");
                // ще чинний у цьому місяці запис (сумісництво, переоформлення) — окремий
                if id == employee || left < "1900" || left >= m.first.as_str() {
                    continue;
                }
                elsewhere |= !before
                    .rows(c, &accrued, "Сотрудник", &id, |r| {
                        text(r, "ПериодДействия") == month_start
                            && get(r, "НачислениеУдержание") == kind
                    })?
                    .is_empty();
            }
        }
        if elsewhere {
            warn(
                &mut out,
                format!("{name}: за цей місяць нараховано на інший, закритий кадровий запис цієї особи; перевірте, рядок не заповнено."),
            );
            continue;
        }
        // давно не нараховували — можлива тривала відсутність, якої база не знає
        let latest = before
            .rows(c, &accrued, "Сотрудник", &employee, |r| {
                text(r, "ПериодДействия") < month_start.as_str()
            })?
            .iter()
            .map(|r| text(r, "ПериодДействия").get(..7).unwrap_or("").to_string())
            .max();
        if let Some(latest) = latest {
            if latest < previous_month(&m) && from == m.first {
                warn(
                    &mut out,
                    format!("{name}: востаннє нараховано за {latest}, перевірте, чи працював у цьому місяці."),
                );
            }
        }
        // переведення в середині місяця дає окремий рядок на кожен проміжок
        for (from, to, job) in moves.split(&employee, &from, &to) {
            let unit = job
                .department
                .clone()
                .map_or_else(|| get(&row, "ТекущееПодразделение"), Value::Blob);
            if !empty(&department) && unit != department {
                continue;
            }
            let sheet =
                timesheet::worked(c, &employee, m.year, m.month, day_of(&from), day_of(&to))?;
            if let timesheet::Sheet::Full(away) = &sheet {
                if away.conflict {
                    warn(
                        &mut out,
                        format!("{name}: перевірте суперечливі відмітки у табелі."),
                    );
                }
                // оплачувану відсутність нараховують вручну, тому її рядок лишається
                if away.days == 0 && !away.extra {
                    let name = title(c, &employee)?;
                    warn(
                        &mut out,
                        format!("{name}: за табелем не працював, рядок не додано."),
                    );
                    continue;
                }
            }
            let tariff = data
                .staff
                .one(c, "Сотрудник", &employee)
                .map(|r| data.staff.number(&r, "ТекущаяТарифнаяСтавка", 2))?;
            let size = match (tariff, &previous) {
                (0, Some((_, size))) => *size,
                _ => tariff,
            };
            let size = job.salary.unwrap_or(size);
            if size == 0 {
                warn(
                    &mut out,
                    format!("{name}: у базі немає тарифної ставки, рядок не заповнено."),
                );
                continue;
            }
            let (first, last) = (day_of(&from), day_of(&to));
            let (worked_days, worked_hours) = match &days {
                Some(days) => calendar::worked(days, first, last),
                None => (0, 0),
            };
            let whole = first == 1 && last == m.days;
            // увесь місяць — норма документа, інакше робочі дні календаря
            let mut counted = if whole {
                (out.norm_days, out.norm_hours)
            } else {
                (
                    i64::from(worked_days).min(out.norm_days),
                    i64::from(worked_hours).min(out.norm_hours),
                )
            };
            match sheet {
                timesheet::Sheet::Empty => {}
                timesheet::Sheet::Partial => warn(
                    &mut out,
                    format!("{name}: табель заповнено не повністю, дні взято з календаря."),
                ),
                timesheet::Sheet::Full(sheet) => {
                    // повністю відпрацьований графік не зменшує оплату, хоч скільки в ньому днів
                    if !sheet.whole {
                        counted = (
                            i64::from(sheet.days).min(out.norm_days),
                            i64::from(sheet.hours).min(out.norm_hours),
                        );
                        if !sheet.standard {
                            warn(
                            &mut out,
                            format!("{name}: графік відрізняється від норми документа, перевірте дні та суму."),
                        );
                        }
                    }
                    if sheet.assumed {
                        warn(
                            &mut out,
                            format!(
                                "{name}: табель заповнено не повністю, решту днів взято з графіка."
                            ),
                        );
                    }
                    if sheet.extra {
                        let hourly = if out.norm_hours > 0 {
                            size / out.norm_hours
                        } else {
                            0
                        };
                        let text = match surcharge::amounts(
                            hourly,
                            sheet.night,
                            sheet.evening,
                            sheet.overtime,
                            &surcharge::Rates::at(c, &from)?,
                        ) {
                            Ok(a) if a.total() > 0 && hourly > 0 => format!(
                                "{name}: у табелі є нічні, вечірні чи надурочні години; за законом доплата {}, нарахуйте її вручну.",
                                shown(a.total())
                            ),
                            Err(e) => format!("{name}: {e}"),
                            _ => format!(
                                "{name}: у табелі є час, що оплачується окремо, нарахуйте його вручну."
                            ),
                        };
                        warn(&mut out, text);
                    }
                }
            }
            out.accruals.push(Accrual {
                employee: to_key(&employee),
                department: to_key(&unit),
                position: to_key(
                    &job.position
                        .clone()
                        .map_or_else(|| get(&row, "ТекущаяДолжность"), Value::Blob),
                ),
                kind: to_key(&kind),
                from,
                to,
                size: shown(size),
                result: String::new(),
                days: counted.0,
                hours: counted.1,
                auto: true,
            });
        }
    }
    recalculate(c, &mut out, period, number, own)?;
    Ok(out)
}

fn previous_month(m: &Month) -> String {
    let (year, month) = if m.month == 1 {
        (m.year - 1, 12)
    } else {
        (m.year, m.month - 1)
    };
    format!("{year:04}-{month:02}")
}

fn day_of(date: &str) -> u32 {
    date.get(8..10).and_then(|d| d.parse().ok()).unwrap_or(0)
}

/// Перераховує суми рядків, податки та внески.
pub(crate) fn recalculate(
    c: &Connection,
    salary: &mut Salary,
    period: &str,
    number: &str,
    own: &[u8],
) -> Result<()> {
    let m = parse_month(&salary.month)?;
    norm(c, salary, &m)?;
    let data = Data::open(c)?;
    let before = Before::new(c, period, number, own)?;

    let current = Src::open(c, "ТекущиеКадровыеДанныеСотрудников", None)?;
    let mut accruals = std::mem::take(&mut salary.accruals);
    for (i, a) in accruals.iter_mut().enumerate() {
        if a.employee.is_empty() || a.kind.is_empty() {
            return Err(Error(format!(
                "Нарахування, рядок {}: виберіть працівника та вид нарахування.",
                i + 1
            )));
        }
        if a.department.is_empty() {
            let job = current.one(c, "Сотрудник", &value(&a.employee)?)?;
            a.department = to_key(&get(&job, "ТекущееПодразделение"));
            a.position = to_key(&get(&job, "ТекущаяДолжность"));
        }
        let kind = value(&a.kind)?;
        let name = title(c, &get(&data.kind(c, &kind)?, "СпособРасчета"))?;
        if a.from.is_empty() {
            a.from.clone_from(&m.first);
        }
        if a.to.is_empty() {
            a.to.clone_from(&m.last);
        }
        let employee = title(c, &value(&a.employee)?)?;
        match method(&name) {
            Some(Method::Fixed) => {
                if a.result.is_empty() {
                    a.result.clone_from(&a.size);
                } else if !a.auto {
                    a.size.clone_from(&a.result);
                }
            }
            Some(how) if a.auto => {
                let time = Time {
                    days: a.days,
                    hours: a.hours,
                    norm_days: salary.norm_days,
                    norm_hours: salary.norm_hours,
                };
                a.result = shown(calc::accrual(how, sum(&a.size)?, time));
            }
            Some(_) => {}
            None => warn(
                salary,
                format!("{employee}: спосіб «{name}» не рахується, введіть суму вручну."),
            ),
        }
    }
    salary.accruals = accruals;
    for (i, d) in salary.deductions.iter_mut().enumerate() {
        if d.employee.is_empty() || d.kind.is_empty() {
            return Err(Error(format!(
                "Утримання, рядок {}: виберіть працівника та вид утримання.",
                i + 1
            )));
        }
        if d.department.is_empty() {
            let job = current.one(c, "Сотрудник", &value(&d.employee)?)?;
            d.department = to_key(&get(&job, "ТекущееПодразделение"));
        }
        d.result = shown(sum(&d.result)?);
    }
    absences(c, salary, &m, &before)?;

    let old_pit = std::mem::take(&mut salary.pit);
    salary.esv.clear();
    if !salary.preliminary {
        pit(c, salary, &data, &m, &before, &old_pit)?;
        esv(c, salary, &data, &m, &before)?;
        minimum_wage(c, salary, &m)?;
    }
    titles(c, salary)
}

/// Нагадує перевірити відпрацьовані дні тим, у кого в місяці є інші нарахування за період.
fn absences(c: &Connection, salary: &mut Salary, m: &Month, before: &Before) -> Result<()> {
    let accrued = Src::open(c, "НачисленияУдержанияПоСотрудникам", None)?;
    let month_start = format!("{} 00:00:00", m.first);
    let mut found = Vec::new();
    for a in salary.accruals.iter().filter(|a| a.auto) {
        let employee = value(&a.employee)?;
        let rows = before.rows(c, &accrued, "Сотрудник", &employee, |r| {
            let (from, to) = (text(r, "ДатаНачала"), text(r, "ДатаОкончания"));
            text(r, "ПериодДействия") == month_start
                && accrued.number(r, "КалендарныеДни", 0) > 0
                && accrued.number(r, "ОтработаноДней", 0) == 0
                && from.get(..10) != to.get(..10)
                && !(from.starts_with(&m.first) && to.starts_with(&m.last))
        })?;
        let other = salary
            .accruals
            .iter()
            .any(|o| !o.auto && o.employee == a.employee && (o.from != m.first || o.to != m.last));
        if !rows.is_empty() || other {
            found.push(title(c, &employee)?);
        }
    }
    for name in found {
        warn(
            salary,
            format!("{name}: у місяці є відпустка чи лікарняний, перевірте відпрацьовані дні."),
        );
    }
    Ok(())
}

/// ПДФО та військовий збір: за людиною й видом доходу, наростаючим підсумком за місяць.
fn pit(
    c: &Connection,
    salary: &mut Salary,
    data: &Data,
    m: &Month,
    before: &Before,
    old: &[Pit],
) -> Result<()> {
    // (людина, вид доходу) у порядку появи
    let mut incomes: Vec<(Value, Value, i64)> = Vec::new();
    for a in &salary.accruals {
        let kind = data.kind(c, &value(&a.kind)?)?;
        let income = get(&kind, "ДоходНДФЛ");
        if empty(&income) {
            continue;
        }
        let person = data.person(c, &value(&a.employee)?)?;
        let amount = sum(&a.result)?;
        match incomes.iter_mut().find(|i| i.0 == person && i.1 == income) {
            Some(i) => i.2 += amount,
            None => incomes.push((person, income, amount)),
        }
    }
    let register = Src::open(c, "НДФЛПоСотрудникам", None)?;
    let month_start = format!("{} 00:00:00", m.first);
    let date = format!("{} 23:59:59", m.last);
    for (person, income, amount) in incomes {
        let info = data.income_kinds.one(c, "ID", &income)?;
        let keep = |r: &Record| text(r, "НалоговыйПериод") == month_start;
        let prior = before.rows(c, &register, "ФизическоеЛицо", &person, keep)?;
        let of = |kind: &Value| -> (i64, i64) {
            prior
                .iter()
                .filter(|r| get(r, "ДоходНДФЛ") == *kind)
                .fold((0, 0), |(a, b), r| {
                    (
                        a + register.number(r, "Доход", 2),
                        b + register.number(r, "Налог", 2),
                    )
                })
        };
        if amount == 0 {
            continue;
        }
        let person_key = to_key(&person);
        let income_key = to_key(&income);
        // пільгу задає людина; вона зберігається під час перерахунку
        let chosen = old
            .iter()
            .find(|p| p.person == person_key && p.income == income_key && !p.benefit.is_empty());
        let (income_before, tax_before) = of(&income);
        let (benefit_kind, count) =
            chosen.map_or((String::new(), 0), |p| (p.benefit.clone(), p.benefit_count));
        let benefit = if benefit_kind.is_empty() || !flag(&info, "УчитыватьНСЛ") {
            0
        } else {
            benefit(
                c,
                &income,
                &value(&benefit_kind)?,
                count,
                income_before + amount,
                m,
            )?
        };
        let rate_kind = get(&info, "ВидСтавкиРезидента");
        let tax = calc::tax(
            income_before,
            amount,
            benefit,
            data.rate(c, &rate_kind, &date)?,
            tax_before,
        );
        salary.pit.push(Pit {
            person: person_key.clone(),
            income: income_key,
            base: shown(amount),
            tax: shown(tax),
            benefit: benefit_kind,
            benefit_count: count,
            benefit_sum: shown(benefit),
        });
        let levy = get(&info, "ОблагаетсяВоеннымСбором2021");
        if empty(&levy) {
            continue;
        }
        let levy_info = data.income_kinds.one(c, "ID", &levy)?;
        let (income_before, tax_before) = of(&levy);
        let rate = data.rate(c, &get(&levy_info, "ВидСтавкиРезидента"), &date)?;
        salary.pit.push(Pit {
            person: person_key,
            income: to_key(&levy),
            base: shown(amount),
            tax: shown(calc::tax(income_before, amount, 0, rate, tax_before)),
            ..Pit::default()
        });
    }
    Ok(())
}

/// Сума податкової соціальної пільги за видом на місяць.
fn benefit(
    c: &Connection,
    income: &Value,
    kind: &Value,
    count: i64,
    total: i64,
    m: &Month,
) -> Result<i64> {
    let sizes = Src::open(c, "РазмерыЛьготНДФЛ", None)?;
    let living = Src::open(c, "ПрожиточныеМинимумы", None)?;
    let kinds = Src::open(c, "ВидыЛьготПоНДФЛ", None)?;
    let date = format!("{} 23:59:59", m.last);
    let missing = || Error("У базі немає розміру податкової соціальної пільги.".into());
    let size = sizes
        .latest(c, "ДоходНДФЛ", income, &date, |_| true)?
        .ok_or_else(missing)?;
    // прожитковий мінімум працездатних на 1 січня року
    let january = format!("{}-01-01 23:59:59", m.year);
    let groups: Vec<Value> = c
        .prepare(&format!(
            "SELECT DISTINCT {} FROM t{}",
            living.t.sql("СоциальнаяГруппа"),
            living.t.id
        ))?
        .query_map([], |r| r.get(0))?
        .collect::<std::result::Result<_, _>>()?;
    let mut minimum = None;
    for group in groups {
        if title(c, &group)? == "Працездатні" {
            minimum = living.latest(c, "СоциальнаяГруппа", &group, &january, |_| true)?;
        }
    }
    let minimum = minimum.ok_or_else(missing)?;
    let info = kinds.one(c, "ID", kind)?;
    Ok(calc::benefit(
        total,
        count,
        sizes.number(&size, "Порог", 2),
        living.number(&minimum, "Размер", 2),
        sizes.number(&size, "Ставка", 4),
        kinds.number(&info, "РазмерНДФЛ", 2),
    ))
}

const GENERAL: &str = "Найманий працівник на загальних підставах";
const DISABLED: &str = "Найманий працівник (інвалід)";

/// Чи діє в місяці довідка про інвалідність.
fn disabled(c: &Connection, person: &Value, m: &Month) -> Result<bool> {
    let name = "СведенияОбИнвалидностиФизическихЛиц";
    if meta::table(c, name, None)?.is_none() {
        return Ok(false);
    }
    let register = Src::open(c, name, None)?;
    let date = format!("{} 23:59:59", m.last);
    let last = register.latest(c, "ФизическоеЛицо", person, &date, |_| true)?;
    Ok(last.is_some_and(|r| {
        let until = text(&r, "ДействуетДо").get(..10).unwrap_or("");
        flag(&r, "Инвалидность") && (until < "1900" || until >= m.first.as_str())
    }))
}

/// Категорія ЄСВ з такою назвою серед параметрів категорій.
fn category_named(c: &Connection, params: &Src, wanted: &str) -> Result<Option<Value>> {
    let found = enumeration(c, params, "Категория", wanted)?;
    Ok((!empty(&found)).then_some(found))
}

/// ЄСВ на фонд оплати праці за людиною та видом нарахування.
fn esv(c: &Connection, salary: &mut Salary, data: &Data, m: &Month, before: &Before) -> Result<()> {
    struct Group {
        person: Value,
        employee: Value,
        kind: Value,
        amount: i64,
        /// Є оплата за час за повний місяць.
        timed: bool,
    }
    let mut groups: Vec<Group> = Vec::new();
    for a in &salary.accruals {
        let kind = data.kind(c, &value(&a.kind)?)?;
        let esv_kind = get(&kind, "ВидЕСВ");
        if empty(&esv_kind) {
            continue;
        }
        let employee = value(&a.employee)?;
        let person = data.person(c, &employee)?;
        let name = title(c, &get(&kind, "СпособРасчета"))?;
        let timed = !matches!(method(&name), None | Some(Method::Fixed));
        let amount = sum(&a.result)?;
        match groups
            .iter_mut()
            .find(|g| g.person == person && g.kind == esv_kind)
        {
            Some(g) => {
                g.amount += amount;
                g.timed |= timed;
            }
            None => groups.push(Group {
                person,
                employee,
                kind: esv_kind,
                amount,
                timed,
            }),
        }
    }
    // мінімальна база доповнюється до основної зарплати, тож вона остання
    groups.sort_by_cached_key(|g| {
        let main = title(c, &g.kind).is_ok_and(|t| t == "Основна зарплата");
        u8::from(main)
    });

    let params = Src::open(c, "ПараметрыКатегорийЕСВ", None)?;
    let scale = Src::open(c, "ШкалаСтавокНалогов", None)?;
    let limits = Src::open(c, "ПределыСтраховыхВзносов", None)?;
    let register = Src::open(c, "ЕСВПоСотрудникам", None)?;
    let current = Src::open(c, "ТекущиеКадровыеДанныеСотрудников", None)?;
    let organization = value(&salary.organization)?;
    let date = format!("{} 23:59:59", m.last);
    let month_start = format!("{} 00:00:00", m.first);
    // (людина, дохід, донараховане) разом з уже порахованим у цьому документі
    let mut totals: Vec<(Value, i64, i64)> = Vec::new();

    for g in &groups {
        let name = title(c, &g.employee)?;
        let mut category = get(
            &data.staff.one(c, "Сотрудник", &g.employee)?,
            "ТекущаяКатегорияЕСВ",
        );
        if empty(&category) {
            category = category_named(c, &params, GENERAL)?.unwrap_or(category);
            warn(
                salary,
                format!("{name}: категорію ЄСВ не задано, взято загальну."),
            );
        }
        if disabled(c, &g.person, m)? && title(c, &category)? == GENERAL {
            category = category_named(c, &params, DISABLED)?.unwrap_or(category);
            warn(
                salary,
                format!(
                    "{name}: за довідкою про інвалідність застосовано відповідну категорію ЄСВ."
                ),
            );
        }
        let mut found = params.latest(c, "Категория", &category, &date, |r| {
            get(r, "Вид") == g.kind
        })?;
        // лікарняні та декретні мають власну пов’язану категорію
        if let Some(r) = &found {
            let linked = get(r, "СвязаннаяКатегория");
            if empty(&get(r, "ЕСВФОТ")) && !empty(&linked) {
                category = linked;
                found = params.latest(c, "Категория", &category, &date, |r| {
                    get(r, "Вид") == g.kind
                })?;
            }
        }
        let tax = found.map_or(Value::Null, |r| get(&r, "ЕСВФОТ"));
        if empty(&tax) {
            warn(
                salary,
                format!("{name}: не задано категорію ЄСВ, внесок не нараховано."),
            );
            continue;
        }
        let rate_row = scale
            .latest(c, "Налог", &tax, &date, |r| {
                let own = get(r, "Организация");
                empty(&own) || own == organization
            })?
            .ok_or_else(|| Error("У базі немає ставки ЄСВ.".into()))?;
        let rate = scale.number(&rate_row, "Ставка", 4);
        let limit = limits
            .latest(c, "ВидЕСВ", &g.kind, &date, |_| true)?
            .ok_or_else(|| Error("У базі немає граничної бази ЄСВ.".into()))?;
        let maximum = limits.number(&limit, "Предел", 2);
        let floor = limits.number(&limit, "МинимальнаяБаза", 2);

        let at = match totals.iter().position(|t| t.0 == g.person) {
            Some(at) => at,
            None => {
                let prior = before.rows(
                    c,
                    &register,
                    "ФизическоеЛицо",
                    &g.person,
                    |r| text(r, "НалоговыйПериод") == month_start,
                )?;
                totals.push((
                    g.person.clone(),
                    prior.iter().map(|r| register.number(r, "База", 2)).sum(),
                    prior
                        .iter()
                        .map(|r| register.number(r, "БазаДоначисление", 2))
                        .sum(),
                ));
                totals.len() - 1
            }
        };
        let (income_before, top_up_before) = (totals[at].1, totals[at].2);

        // мінімум: основне місце роботи, повний місяць, звичайна ставка
        let job = current.one(c, "Сотрудник", &g.employee)?;
        let hired = text(&job, "ДатаПриема").get(..10).unwrap_or("");
        let fired = text(&job, "ДатаУвольнения").get(..10).unwrap_or("");
        let full = hired <= m.first.as_str() && (fired < "1900" || fired >= m.last.as_str());
        let applies = title(c, &get(&job, "ТекущийВидЗанятости"))? == "Основне місце роботи"
            && full
            && rate == 2200
            && (g.timed || income_before > 0);
        let result = calc::esv(
            g.amount,
            income_before,
            top_up_before,
            maximum,
            if applies { floor } else { 0 },
            rate,
        );
        totals[at].1 += result.income;
        totals[at].2 += result.top_up;
        salary.esv.push(EsvRow {
            person: to_key(&g.person),
            kind: to_key(&g.kind),
            category: to_key(&category),
            tax: to_key(&tax),
            article: to_key(&get(&rate_row, "СтатьяНалоговойДекларации")),
            income: shown(result.income),
            base: shown(result.base),
            top_up: shown(result.top_up),
            amount: shown(result.amount),
            top_up_amount: shown(result.top_up_amount),
            rate: scaled(rate, 4),
            limit: shown(maximum),
            minimum: shown(floor),
        });
    }
    Ok(())
}

/// Нагадує про місячну оплату, нижчу за мінімальну: доплата поки вручну.
fn minimum_wage(c: &Connection, salary: &mut Salary, m: &Month) -> Result<()> {
    let wages = Src::open(c, "МинимальнаяОплатаТруда", None)?;
    let date = format!("{} 23:59:59", m.last);
    let last: Option<(String, i64)> = c
        .query_row(
            &format!(
                "SELECT {0}, {1} FROM t{2} WHERE {0} <= ?1 ORDER BY {0} DESC LIMIT 1",
                wages.t.sql("Period"),
                wages.t.sql("Размер"),
                wages.t.id
            ),
            [&date],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let Some((_, raw)) = last else {
        return Ok(());
    };
    let minimum = rescale(raw, wages.scales.get("Размер").copied().unwrap_or(0), 2);
    let mut low = Vec::new();
    for a in salary.accruals.iter().filter(|a| a.auto) {
        if a.days >= salary.norm_days && sum(&a.result)? < minimum {
            low.push(title(c, &value(&a.employee)?)?);
        }
    }
    for name in low {
        let text = format!(
            "{name}: нараховано менше мінімальної зарплати {}, перевірте доплату.",
            shown(minimum)
        );
        warn(salary, text);
    }
    Ok(())
}

fn titles(c: &Connection, salary: &mut Salary) -> Result<()> {
    let mut keys = vec![salary.organization.clone(), salary.department.clone()];
    for a in &salary.accruals {
        keys.extend([
            a.employee.clone(),
            a.department.clone(),
            a.position.clone(),
            a.kind.clone(),
        ]);
    }
    for d in &salary.deductions {
        keys.extend([d.employee.clone(), d.kind.clone()]);
    }
    for p in &salary.pit {
        keys.extend([p.person.clone(), p.income.clone(), p.benefit.clone()]);
    }
    for e in &salary.esv {
        keys.extend([e.person.clone(), e.kind.clone(), e.tax.clone()]);
    }
    for k in keys {
        if !k.is_empty() && !salary.titles.contains_key(&k) {
            let name = title(c, &value(&k)?)?;
            salary.titles.insert(k, name);
        }
    }
    Ok(())
}

// ----- проведення -----

/// Рядок нарахування для розподілу ЄСВ: людина, вид ЄСВ, сума, рахунок і субконто витрат.
type Expense = (Value, Value, i64, Vec<u8>, Vec<Value>);

/// Спосіб відображення в обліку: рахунки та значення субконто.
#[derive(Default, Clone)]
struct Reflection {
    dt: Account,
    ct: Account,
    /// Значення субконто сторони за назвою довідника.
    dt_values: Vec<Value>,
    ct_values: Vec<Value>,
}

type Account = Option<Vec<u8>>;

fn blob(v: Value) -> Account {
    match v {
        Value::Blob(b) if b.iter().any(|x| *x != 0) => Some(b),
        _ => None,
    }
}

fn reflection(c: &Connection, methods: &Src, id: &Value) -> Result<Reflection> {
    if empty(id) {
        return Ok(Reflection::default());
    }
    let r = methods.one(c, "ID", id)?;
    let values = |prefix: &str| -> Vec<Value> {
        (1..=3)
            .map(|i| get(&r, &format!("{prefix}{i}")))
            .filter(|v| !empty(v))
            .collect()
    };
    Ok(Reflection {
        dt: blob(get(&r, "СчетДт")),
        ct: blob(get(&r, "СчетКт")),
        dt_values: values("СубконтоДт"),
        ct_values: values("СубконтоКт"),
    })
}

/// Спосіб відображення нарахування: заданий видом або працівником, підрозділом, організацією.
fn accrual_reflection(
    c: &Connection,
    methods: &Src,
    kind: &Record,
    employee: &Value,
    department: &Value,
    organization: &Value,
    date: &str,
) -> Result<Reflection> {
    let by_kind = get(kind, "СпособОтраженияВБухучете");
    let strategy = title(c, &get(kind, "СтратегияОтраженияВУчете"))?;
    if strategy == "Як задано виду розрахунку" {
        return reflection(c, methods, &by_kind);
    }
    for (register, field, v) in [
        ("БухучетЗарплатыСотрудников", "Сотрудник", employee),
        ("БухучетЗарплатыПодразделений", "Подразделение", department),
        ("БухучетЗарплатыОрганизаций", "Организация", organization),
    ] {
        if meta::table(c, register, None)?.is_none() {
            continue;
        }
        let src = Src::open(c, register, None)?;
        if let Some(r) = src.latest(c, field, v, date, |_| true)? {
            let id = get(&r, "СпособОтраженияЗарплатыВБухучете");
            if !empty(&id) {
                return reflection(c, methods, &id);
            }
        }
    }
    reflection(c, methods, &by_kind)
}

/// Сторона проводки: субконто заповнюються значеннями за їхніми довідниками.
pub(crate) fn side(c: &Connection, account: &[u8], values: &[Value]) -> Result<Posting> {
    let mut p = Posting::new(
        c,
        &Side {
            account: hex(account),
            ..Side::default()
        },
    )?;
    for (_, slot, source) in &mut p.dims {
        let input::Values::Catalog(name) = source else {
            continue;
        };
        let Some(t) = meta::table(c, name, None)? else {
            continue;
        };
        t.index(c, "ID")?;
        for v in values {
            if !empty(v) && !t.rows(c, "ID", v)?.is_empty() {
                *slot = v.clone();
                break;
            }
        }
    }
    Ok(p)
}

pub(crate) fn account(c: &Connection, code: &str) -> Result<Account> {
    Ok(
        c.query_row("SELECT id FROM account WHERE code = ?1", [code], |r| {
            r.get(0)
        })
        .optional()?,
    )
}

/// Значення перелічення з такою назвою серед уже записаних у реквізиті.
pub(crate) fn enumeration(c: &Connection, table: &Src, name: &str, wanted: &str) -> Result<Value> {
    let found: Vec<Value> = c
        .prepare(&format!(
            "SELECT DISTINCT {} FROM t{}",
            table.t.sql(name),
            table.t.id
        ))?
        .query_map([], |r| r.get(0))?
        .collect::<std::result::Result<_, _>>()?;
    for v in found {
        if title(c, &v)? == wanted {
            return Ok(v);
        }
    }
    Ok(Value::Null)
}

/// Рядки одного регістру документа.
pub(crate) struct Register {
    pub(crate) src: Src,
    lines: i64,
}

impl Register {
    pub(crate) fn open(c: &Connection, name: &str, kind: &str) -> Result<Self> {
        Ok(Register {
            src: Src::open(c, name, Some(kind))?,
            lines: 0,
        })
    }

    pub(crate) fn add(
        &mut self,
        c: &Connection,
        month_start: &str,
        id: &[u8],
        organization: &Value,
        mut values: Vec<(&str, Value)>,
    ) -> Result<()> {
        self.lines += 1;
        values.extend([
            ("Period", Value::Text(month_start.into())),
            ("Recorder", Value::Blob(id.to_vec())),
            ("LineNo", Value::Integer(self.lines)),
            ("Active", Value::Integer(1)),
            ("Организация", organization.clone()),
        ]);
        self.src.t.insert(c, values)
    }
}

/// Записує табличні частини, регістри та проводки. Повертає реквізити шапки.
pub(crate) fn post(
    c: &Connection,
    salary: &Salary,
    period: &str,
    number: &str,
    id: &[u8],
) -> Result<Vec<(&'static str, Value)>> {
    let mut salary = salary.clone();
    // записується саме те, що показано: суми рядків не перераховуються мовчки
    let shown_rows = salary.clone();
    recalculate(c, &mut salary, period, number, id)?;
    let same = |a: &str, b: &str| sum(a).ok() == sum(b).ok();
    let changed = salary.accruals.len() != shown_rows.accruals.len()
        || salary.pit.len() != shown_rows.pit.len()
        || salary.esv.len() != shown_rows.esv.len()
        || salary
            .accruals
            .iter()
            .zip(&shown_rows.accruals)
            .any(|(a, b)| !same(&a.result, &b.result))
        || salary
            .pit
            .iter()
            .zip(&shown_rows.pit)
            .any(|(a, b)| !same(&a.tax, &b.tax))
        || salary
            .esv
            .iter()
            .zip(&shown_rows.esv)
            .any(|(a, b)| !same(&a.amount, &b.amount));
    if changed {
        return Err(Error(
            "Суми змінилися: натисніть «Перерахувати» та перевірте перед записом.".into(),
        ));
    }
    if salary.accruals.is_empty() && salary.deductions.is_empty() {
        return Err(Error("Додайте хоча б один рядок.".into()));
    }
    let m = parse_month(&salary.month)?;
    let month_start = format!("{} 00:00:00", m.first);
    let data = Data::open(c)?;
    let organization = value(&salary.organization)?;
    let doc = Value::Blob(id.to_vec());
    let text_value = |s: &str| Value::Text(s.into());
    let integer = Value::Integer;

    let accrual_part = Src::open(c, &format!("{DOC}.Начисления"), None)?;
    let people_part = meta::table(c, &format!("{DOC}.ФизическиеЛица"), None)?;
    let mut persons: Vec<Value> = Vec::new();
    for (i, a) in salary.accruals.iter().enumerate() {
        let employee = value(&a.employee)?;
        if empty(&employee) || a.kind.is_empty() {
            return Err(Error(format!(
                "Рядок {}: вкажіть працівника та вид нарахування.",
                i + 1
            )));
        }
        let person = data.person(c, &employee)?;
        if !persons.contains(&person) {
            persons.push(person);
        }
        accrual_part.t.insert(
            c,
            vec![
                ("_Owner", doc.clone()),
                ("LineNo", integer(i as i64 + 1)),
                ("Сотрудник", employee),
                ("Подразделение", value(&a.department)?),
                ("Должность", value(&a.position)?),
                ("Начисление", value(&a.kind)?),
                ("ДатаНачала", text_value(&format!("{} 00:00:00", a.from))),
                ("ДатаОкончания", text_value(&format!("{} 00:00:00", a.to))),
                ("Размер", accrual_part.store("Размер", sum(&a.size)?, 2)),
                (
                    "Результат",
                    accrual_part.store("Результат", sum(&a.result)?, 2),
                ),
                (
                    "КалендарныеДни",
                    accrual_part.store(
                        "КалендарныеДни",
                        i64::from(day_of(&a.to)) - i64::from(day_of(&a.from)) + 1,
                        0,
                    ),
                ),
                (
                    "ОтработаноДней",
                    accrual_part.store("ОтработаноДней", a.days, 0),
                ),
                (
                    "ОтработаноЧасов",
                    accrual_part.store("ОтработаноЧасов", a.hours, 0),
                ),
                (
                    "НормаДней",
                    accrual_part.store("НормаДней", salary.norm_days, 0),
                ),
                (
                    "НормаЧасов",
                    accrual_part.store("НормаЧасов", salary.norm_hours, 0),
                ),
                (
                    "НормаДнейЗаМесяц",
                    accrual_part.store("НормаДнейЗаМесяц", salary.norm_days, 0),
                ),
                (
                    "НормаЧасовЗаМесяц",
                    accrual_part.store("НормаЧасовЗаМесяц", salary.norm_hours, 0),
                ),
                ("Авторасчет", integer(i64::from(a.auto))),
            ],
        )?;
    }

    let deduction_part = if salary.deductions.is_empty() {
        None
    } else {
        Some(Src::open(c, &format!("{DOC}.Удержания"), None)?)
    };
    if let Some(part) = &deduction_part {
        for (i, d) in salary.deductions.iter().enumerate() {
            let employee = value(&d.employee)?;
            let amount = sum(&d.result)?;
            if empty(&employee) || d.kind.is_empty() || amount == 0 {
                return Err(Error(format!(
                    "Утримання {}: вкажіть працівника, вид і суму.",
                    i + 1
                )));
            }
            let person = data.person(c, &employee)?;
            if !persons.contains(&person) {
                persons.push(person);
            }
            part.t.insert(
                c,
                vec![
                    ("_Owner", doc.clone()),
                    ("LineNo", integer(i as i64 + 1)),
                    ("Сотрудник", employee),
                    ("Подразделение", value(&d.department)?),
                    ("Удержание", value(&d.kind)?),
                    ("ДатаНачала", text_value(&month_start)),
                    ("ДатаОкончания", text_value(&month_start)),
                    ("Размер", part.store("Размер", amount, 2)),
                    ("Результат", part.store("Результат", amount, 2)),
                ],
            )?;
        }
    }
    if let Some(part) = &people_part {
        for (i, person) in persons.iter().enumerate() {
            part.insert(
                c,
                vec![
                    ("_Owner", doc.clone()),
                    ("LineNo", integer(i as i64 + 1)),
                    ("ФизическоеЛицо", person.clone()),
                ],
            )?;
        }
    }

    let mut summary = Vec::new();
    for person in &persons {
        summary.push(title(c, person)?);
    }
    let summary: String = summary.join(", ").chars().take(100).collect();
    let document = Src::open(c, DOC, Some("Документ"))?;
    let header = vec![
        ("МесяцНачисления", text_value(&month_start)),
        ("Организация", organization.clone()),
        ("Подразделение", value(&salary.department)?),
        (
            "Ответственный",
            input::usual(c, &document.t, "Ответственный")?,
        ),
        ("КраткийСоставДокумента", Value::Text(summary)),
        ("ЭтоПересчетНДФЛ", integer(0)),
        (
            "ПредварительныйРасчет",
            integer(i64::from(salary.preliminary)),
        ),
        ("КорректироватьНДФЛ", integer(0)),
        ("КорректироватьВзносы", integer(0)),
        ("РучнаяКорректировка", integer(0)),
    ];
    // аванс нічого не нараховує в обліку
    if salary.preliminary {
        return Ok(header);
    }
    taxes_parts(c, &salary, id, &month_start)?;
    movements(c, &salary, &data, &m, period, id, &organization)?;
    Ok(header)
}

/// Табличні частини податків і внесків.
fn taxes_parts(c: &Connection, salary: &Salary, id: &[u8], month_start: &str) -> Result<()> {
    let doc = Value::Blob(id.to_vec());
    let data = Data::open(c)?;
    let part = Src::open(c, &format!("{DOC}.НДФЛ"), None)?;
    for (i, p) in salary.pit.iter().enumerate() {
        let info = data.income_kinds.one(c, "ID", &value(&p.income)?)?;
        let base = sum(&p.base)?;
        part.t.insert(
            c,
            vec![
                ("_Owner", doc.clone()),
                ("LineNo", Value::Integer(i as i64 + 1)),
                ("ФизическоеЛицо", value(&p.person)?),
                ("ДоходНДФЛ", value(&p.income)?),
                ("НалоговыйПериод", Value::Text(month_start.into())),
                ("ВидСтавки", get(&info, "ВидСтавкиРезидента")),
                ("УвеличеннаяСтавка", get(&info, "ВидСтавкиУвеличенная")),
                ("Налог", part.store("Налог", sum(&p.tax)?, 2)),
                ("Доход", part.store("Доход", base, 2)),
                ("ДоходПолный", part.store("ДоходПолный", base, 2)),
                ("Льгота", value(&p.benefit)?),
                (
                    "КоличествоЛьгот",
                    part.store("КоличествоЛьгот", p.benefit_count, 0),
                ),
                (
                    "СуммаЛьготы",
                    part.store("СуммаЛьготы", sum(&p.benefit_sum)?, 2),
                ),
                ("Авторасчет", Value::Integer(1)),
            ],
        )?;
    }
    let part = Src::open(c, &format!("{DOC}.ВзносыФОТ"), None)?;
    for (i, e) in salary.esv.iter().enumerate() {
        let mut values = esv_values(&part, e, month_start)?;
        values.extend([
            ("_Owner", doc.clone()),
            ("LineNo", Value::Integer(i as i64 + 1)),
            ("Результат", part.store("Результат", sum(&e.amount)?, 2)),
            ("Авторасчет", Value::Integer(1)),
        ]);
        part.t.insert(c, values)?;
    }
    Ok(())
}

/// Реквізити внеску, спільні для табличної частини та регістру.
fn esv_values(src: &Src, e: &EsvRow, month_start: &str) -> Result<Vec<(&'static str, Value)>> {
    let money = |name: &str, v: &str| -> Result<Value> { Ok(src.store(name, sum(v)?, 2)) };
    let end = {
        let m = parse_month(month_start.get(..7).unwrap_or_default())?;
        format!("{} 00:00:00", m.last)
    };
    Ok(vec![
        ("ФизическоеЛицо", value(&e.person)?),
        ("Налог", value(&e.tax)?),
        ("СтатьяНалоговойДекларации", value(&e.article)?),
        ("ВидЕСВ", value(&e.kind)?),
        ("КатегорияЕСВ", value(&e.category)?),
        ("Предел", money("Предел", &e.limit)?),
        ("МинимальнаяБаза", money("МинимальнаяБаза", &e.minimum)?),
        ("База", money("База", &e.income)?),
        ("БазаВзноса", money("БазаВзноса", &e.base)?),
        ("БазаДоначисление", money("БазаДоначисление", &e.top_up)?),
        (
            "РезультатДоначисление",
            money("РезультатДоначисление", &e.top_up_amount)?,
        ),
        ("Ставка", src.store("Ставка", parse_scaled(&e.rate, 4)?, 4)),
        ("КоэффициентСтавки", src.store("КоэффициентСтавки", 1, 0)),
        ("ДатаНачала", Value::Text(month_start.into())),
        ("ДатаОкончания", Value::Text(end)),
        ("ТипНачисления", Value::Integer(0)),
    ])
}

/// Регістри та проводки.
fn movements(
    c: &Connection,
    salary: &Salary,
    data: &Data,
    m: &Month,
    period: &str,
    id: &[u8],
    organization: &Value,
) -> Result<()> {
    const ACCUMULATION: &str = "Регістр накопичення";
    let month_start = format!("{} 00:00:00", m.first);
    let date = format!("{} 23:59:59", m.last);
    let methods = Src::open(c, "СпособыОтраженияЗарплатыВРеглУчете", None)?;
    let mut by_person = Register::open(c, "НачисленияУдержанияПоСотрудникам", ACCUMULATION)?;
    let mut settlements = Register::open(c, "ВзаиморасчетыССотрудниками", ACCUMULATION)?;
    let mut withheld = Register::open(c, "ВзаиморасчетыПоУдержаниям", ACCUMULATION)?;
    let mut pit_staff = Register::open(c, "НДФЛПоСотрудникам", ACCUMULATION)?;
    let mut pit_debts = Register::open(c, "ВзаиморасчетыПоНДФЛ", ACCUMULATION)?;
    let mut esv_staff = Register::open(c, "ЕСВПоСотрудникам", ACCUMULATION)?;
    let mut esv_debts = Register::open(c, "ВзаиморасчетыПоВзносамВФонды", ACCUMULATION)?;
    let mut calculation = Register::open(c, "Начисления", "Регістр розрахунку")?;
    let month = Value::Text(month_start.clone());
    let salary_account =
        account(c, "661")?.ok_or_else(|| Error("У плані рахунків немає рахунку 661.".into()))?;

    let mut line = 0i64;
    // (людина, вид ЄСВ) → (сума нарахування, сторона витрат) для розподілу внеску
    let mut expenses: Vec<Expense> = Vec::new();
    // людина → разом нараховано та рахунок розрахунків
    let mut totals: Vec<(Value, i64, Vec<u8>)> = Vec::new();
    // (людина, вид доходу) → рахунок розрахунків
    let mut accounts: Vec<(Value, Value, Vec<u8>)> = Vec::new();

    for a in &salary.accruals {
        let employee = value(&a.employee)?;
        let person = data.person(c, &employee)?;
        let kind_id = value(&a.kind)?;
        let kind = data.kind(c, &kind_id)?;
        let department = value(&a.department)?;
        let amount = sum(&a.result)?;
        let how = accrual_reflection(
            c,
            &methods,
            &kind,
            &employee,
            &department,
            organization,
            &date,
        )?;
        let kind_account = blob(get(&kind, "СчетУчета"));
        let name = title(c, &kind_id)?;
        let (Some(dt), Some(ct)) = (how.dt.clone(), how.ct.clone().or(kind_account)) else {
            return Err(Error(format!(
                "Для нарахування «{name}» не задано спосіб відображення в обліку."
            )));
        };
        let mut dt_values = how.dt_values.clone();
        dt_values.push(department.clone());

        let common = |src: &Src| -> Vec<(&'static str, Value)> {
            [
                ("ОтработаноДней", a.days),
                ("ОтработаноЧасов", a.hours),
                ("НормаДней", salary.norm_days),
                ("НормаЧасов", salary.norm_hours),
                (
                    "КалендарныеДни",
                    i64::from(day_of(&a.to)) - i64::from(day_of(&a.from)) + 1,
                ),
            ]
            .into_iter()
            .map(|(n, v)| (n, src.store(n, v, 0)))
            .chain([
                ("ДатаНачала", Value::Text(format!("{} 00:00:00", a.from))),
                ("ДатаОкончания", Value::Text(format!("{} 00:00:00", a.to))),
                ("Сотрудник", employee.clone()),
                ("Подразделение", department.clone()),
            ])
            .collect()
        };
        let mut row = common(&by_person.src);
        row.extend([
            ("ФизическоеЛицо", person.clone()),
            ("НачислениеУдержание", kind_id.clone()),
            ("ПериодДействия", month.clone()),
            ("НалоговыйПериодЕСВ", month.clone()),
            ("НалоговыйПериодНДФЛ", month.clone()),
            ("Сумма", by_person.src.store("Сумма", amount, 2)),
        ]);
        by_person.add(c, &month_start, id, organization, row)?;
        let mut row = common(&calculation.src);
        row.extend([
            ("CalcKind", kind_id.clone()),
            ("Storno", Value::Integer(0)),
            ("Результат", calculation.src.store("Результат", amount, 2)),
            ("Размер", calculation.src.store("Размер", sum(&a.size)?, 2)),
            (
                "НормаДнейЗаМесяц",
                calculation
                    .src
                    .store("НормаДнейЗаМесяц", salary.norm_days, 0),
            ),
            (
                "НормаЧасовЗаМесяц",
                calculation
                    .src
                    .store("НормаЧасовЗаМесяц", salary.norm_hours, 0),
            ),
            ("Должность", value(&a.position)?),
            ("Авторасчет", Value::Integer(i64::from(a.auto))),
        ]);
        calculation.add(c, &month_start, id, organization, row)?;

        if amount != 0 {
            line += 1;
            let note = if title(c, &get(&kind, "СчетУчета"))
                .unwrap_or_default()
                .starts_with("663")
                || code(c, &ct)? == "663"
            {
                "Нараховано лікарняні за рахунок підприємства"
            } else {
                "Нараховано зарплата"
            };
            entry(
                c,
                period,
                id,
                line,
                &side(c, &dt, &dt_values)?,
                &side(c, &ct, std::slice::from_ref(&person))?,
                amount,
                organization,
                note,
            )?;
        }
        let esv_kind = get(&kind, "ВидЕСВ");
        expenses.push((person.clone(), esv_kind, amount, dt, dt_values));
        accounts.push((person.clone(), get(&kind, "ДоходНДФЛ"), ct.clone()));
        match totals.iter_mut().find(|t| t.0 == person && t.2 == ct) {
            Some(t) => t.1 += amount,
            None => totals.push((person, amount, ct)),
        }
    }

    let accrued_code = enumeration(c, &settlements.src, "КодОперации", "Нарахування")?;
    for (person, amount, ct) in &totals {
        let values = vec![
            ("RecordKind", Value::Integer(0)),
            ("ФизическоеЛицо", person.clone()),
            ("СчетУчета", Value::Blob(ct.clone())),
            ("ПериодВзаиморасчетов", month.clone()),
            (
                "СуммаВзаиморасчетов",
                settlements.src.store("СуммаВзаиморасчетов", *amount, 2),
            ),
            ("КодОперации", accrued_code.clone()),
        ];
        settlements.add(c, &month_start, id, organization, values)?;
    }

    // ЄСВ: регістри за людиною, проводки — часткою за кожним рядком нарахування
    let method_kind = enumeration(c, &esv_staff.src, "СпособРасчета", "Внески ФОП")?;
    let esv_account = account(c, "651")?;
    for e in &salary.esv {
        let person = value(&e.person)?;
        let amount = sum(&e.amount)?;
        let mut row = esv_values(&esv_staff.src, e, &month_start)?;
        row.extend([
            ("СпособРасчета", method_kind.clone()),
            ("НалоговыйПериод", month.clone()),
            ("Сумма", esv_staff.src.store("Сумма", amount, 2)),
        ]);
        esv_staff.add(c, &month_start, id, organization, row)?;
        let values = vec![
            ("RecordKind", Value::Integer(0)),
            ("Налог", value(&e.tax)?),
            ("СтатьяНалоговойДекларации", value(&e.article)?),
            ("ПериодВзаиморасчетов", month.clone()),
            ("Сумма", esv_debts.src.store("Сумма", amount, 2)),
            (
                "Ставка",
                esv_debts.src.store("Ставка", parse_scaled(&e.rate, 4)?, 4),
            ),
            ("Предел", esv_debts.src.store("Предел", sum(&e.limit)?, 2)),
            ("ФизическоеЛицо", person.clone()),
        ];
        esv_debts.add(c, &month_start, id, organization, values)?;

        let kind = value(&e.kind)?;
        let lines: Vec<_> = expenses
            .iter()
            .filter(|x| x.0 == person && x.1 == kind)
            .collect();
        let weights: Vec<i64> = lines.iter().map(|x| x.2).collect();
        let ct = esv_account
            .clone()
            .ok_or_else(|| Error("У плані рахунків немає рахунку 651.".into()))?;
        let ct = side(c, &ct, &[value(&e.tax)?, value(&e.article)?])?;
        for (x, part) in lines.iter().zip(calc::split(amount, &weights)) {
            if part == 0 {
                continue;
            }
            line += 1;
            // стаття витрат для внеску в 1С не заповнюється — лише підрозділ
            let department: Vec<Value> = x.4.last().cloned().into_iter().collect();
            entry(
                c,
                period,
                id,
                line,
                &side(c, &x.3, &department)?,
                &ct,
                part,
                organization,
                "Нараховано ЄСВ на ФОП",
            )?;
        }
    }

    // ПДФО і військовий збір
    let pdfo_code = enumeration(c, &withheld.src, "КодОперации", "ПДФО")?;
    let pdfo_settlement = enumeration(c, &settlements.src, "КодОперации", "ПДФО")?;
    // людина, рахунок → утримано всього
    let mut kept: Vec<(Value, Vec<u8>, i64)> = Vec::new();
    let mut last_account: Vec<u8> = salary_account.clone();
    for p in &salary.pit {
        let person = value(&p.person)?;
        let income = value(&p.income)?;
        let tax = sum(&p.tax)?;
        let base = sum(&p.base)?;
        let info = data.income_kinds.one(c, "ID", &income)?;
        let levy = title(c, &income)?.starts_with("Військовий збір");
        // збір іде одразу за своїм доходом, тож рахунок той самий
        let from = accounts
            .iter()
            .find(|a| a.0 == person && a.1 == income)
            .map(|a| a.2.clone());
        if let Some(from) = from {
            last_account = from;
        }
        let values = |src: &Src| -> Vec<(&'static str, Value)> {
            vec![
                ("НалоговыйПериод", month.clone()),
                ("ДоходНДФЛ", income.clone()),
                ("Налог", src.store("Налог", tax, 2)),
                ("Доход", src.store("Доход", base, 2)),
                ("ДоходПолный", src.store("ДоходПолный", base, 2)),
                ("Льгота", value(&p.benefit).unwrap_or(Value::Null)),
                (
                    "КоличествоЛьгот",
                    src.store("КоличествоЛьгот", p.benefit_count, 0),
                ),
                ("ВидСтавки", get(&info, "ВидСтавкиРезидента")),
                ("УвеличеннаяСтавка", get(&info, "ВидСтавкиУвеличенная")),
            ]
        };
        let mut row = values(&pit_staff.src);
        row.extend([
            ("ФизическоеЛицо", person.clone()),
            (
                "СуммаЛьготы",
                pit_staff.src.store("СуммаЛьготы", sum(&p.benefit_sum)?, 2),
            ),
        ]);
        pit_staff.add(c, &month_start, id, organization, row)?;
        let mut row = values(&pit_debts.src);
        row.extend([
            ("RecordKind", Value::Integer(0)),
            ("Контрагент", person.clone()),
            ("ПериодВзаиморасчетов", month.clone()),
            ("Авторасчет", Value::Integer(0)),
            ("Сторно", Value::Integer(0)),
        ]);
        pit_debts.add(c, &month_start, id, organization, row)?;
        if tax == 0 {
            continue;
        }
        let how = reflection(c, &methods, &get(&info, "СпособОтраженияВРеглУчете"))?;
        let dt = how.dt.clone().unwrap_or_else(|| last_account.clone());
        let ct = how.ct.clone().ok_or_else(|| {
            Error("Для податку з доходу не задано спосіб відображення в обліку.".into())
        })?;
        let values = vec![
            ("ФизическоеЛицо", person.clone()),
            ("КодОперации", pdfo_code.clone()),
            ("ВидУдержания", income.clone()),
            ("СчетУчета", Value::Blob(dt.clone())),
            (
                "СуммаВзаиморасчетов",
                withheld.src.store("СуммаВзаиморасчетов", tax, 2),
            ),
        ];
        withheld.add(c, &month_start, id, organization, values)?;
        match kept.iter_mut().find(|k| k.0 == person && k.1 == dt) {
            Some(k) => k.2 += tax,
            None => kept.push((person.clone(), dt.clone(), tax)),
        }
        line += 1;
        entry(
            c,
            period,
            id,
            line,
            &side(c, &dt, std::slice::from_ref(&person))?,
            &side(c, &ct, &how.ct_values)?,
            tax,
            organization,
            if levy {
                "Утримано військовий збір"
            } else {
                "Утримано ПДФО"
            },
        )?;
    }
    for (person, dt, amount) in &kept {
        let values = vec![
            ("RecordKind", Value::Integer(1)),
            ("ФизическоеЛицо", person.clone()),
            ("СчетУчета", Value::Blob(dt.clone())),
            ("ПериодВзаиморасчетов", month.clone()),
            (
                "СуммаВзаиморасчетов",
                settlements.src.store("СуммаВзаиморасчетов", *amount, 2),
            ),
            ("КодОперации", pdfo_settlement.clone()),
        ];
        settlements.add(c, &month_start, id, organization, values)?;
    }

    // інші утримання
    if salary.deductions.is_empty() {
        return Ok(());
    }
    let deducted_code = enumeration(c, &withheld.src, "КодОперации", "Утримання")?;
    let deducted_settlement = enumeration(c, &settlements.src, "КодОперации", "Утримання")?;
    let mut calculation = Register::open(c, "Удержания", "Регістр розрахунку")?;
    let kinds = Src::open(c, "Удержания", Some(KINDS))?;
    for d in &salary.deductions {
        let employee = value(&d.employee)?;
        let person = data.person(c, &employee)?;
        let kind = value(&d.kind)?;
        let department = value(&d.department)?;
        let amount = sum(&d.result)?;
        let how = reflection(
            c,
            &methods,
            &get(&kinds.one(c, "ID", &kind)?, "СпособОтраженияВБухучете"),
        )?;
        let credit = match how.ct.clone() {
            Some(ct) => side(c, &ct, &how.ct_values)?,
            None => previous_deduction(c, &kind, id)?.ok_or_else(|| {
                Error("Для утримання не задано проводку: задайте спосіб відображення виду.".into())
            })?,
        };
        let dt = how.dt.clone().unwrap_or_else(|| salary_account.clone());
        line += 1;
        entry(
            c,
            period,
            id,
            line,
            &side(c, &dt, std::slice::from_ref(&person))?,
            &credit,
            amount,
            organization,
            "Утримано інше",
        )?;
        let values = vec![
            ("ФизическоеЛицо", person.clone()),
            ("Сотрудник", employee.clone()),
            ("Подразделение", department.clone()),
            ("НачислениеУдержание", kind.clone()),
            ("Сумма", by_person.src.store("Сумма", amount, 2)),
            ("ДатаНачала", month.clone()),
            ("ДатаОкончания", month.clone()),
        ];
        by_person.add(c, &month_start, id, organization, values)?;
        let values = vec![
            ("RecordKind", Value::Integer(1)),
            ("ФизическоеЛицо", person.clone()),
            ("СчетУчета", Value::Blob(dt.clone())),
            ("ПериодВзаиморасчетов", month.clone()),
            (
                "СуммаВзаиморасчетов",
                settlements.src.store("СуммаВзаиморасчетов", amount, 2),
            ),
            ("КодОперации", deducted_settlement.clone()),
        ];
        settlements.add(c, &month_start, id, organization, values)?;
        let values = vec![
            ("ФизическоеЛицо", person.clone()),
            ("КодОперации", deducted_code.clone()),
            ("ВидУдержания", kind.clone()),
            ("СчетУчета", Value::Blob(dt)),
            (
                "СуммаВзаиморасчетов",
                withheld.src.store("СуммаВзаиморасчетов", amount, 2),
            ),
        ];
        withheld.add(c, &month_start, id, organization, values)?;
        let values = vec![
            ("CalcKind", kind),
            ("BPDateFrom", month.clone()),
            ("BPDateTill", month.clone()),
            ("Сотрудник", employee),
            ("Подразделение", department),
            ("Результат", calculation.src.store("Результат", amount, 2)),
            ("Размер", calculation.src.store("Размер", amount, 2)),
        ];
        calculation.add(c, &month_start, id, organization, values)?;
    }
    Ok(())
}

fn code(c: &Connection, account: &[u8]) -> Result<String> {
    Ok(
        c.query_row("SELECT code FROM account WHERE id = ?1", [account], |r| {
            r.get(0)
        })?,
    )
}

/// Кредит проводки, якою таке утримання записали минулого разу.
fn previous_deduction(c: &Connection, kind: &Value, own: &[u8]) -> Result<Option<Posting>> {
    let register = Src::open(c, "НачисленияУдержанияПоСотрудникам", None)?;
    let mut rows = register.rows(c, "НачислениеУдержание", kind)?;
    rows.sort_by(|a, b| text(b, "Period").cmp(text(a, "Period")));
    for row in rows {
        let Value::Blob(recorder) = get(&row, "Recorder") else {
            continue;
        };
        if recorder == own {
            continue;
        }
        let found: Option<(i64, Vec<u8>)> = c
            .query_row(
                "SELECT line, ct FROM entry WHERE doc = ?1 AND note = 'Утримано інше' LIMIT 1",
                [&recorder],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        if let Some((line, account)) = found {
            let values: Vec<Value> = c
                .prepare("SELECT value FROM entry_dim WHERE doc = ?1 AND line = ?2 AND side = 1")?
                .query_map((&recorder, line), |r| r.get(0))?
                .collect::<std::result::Result<_, _>>()?;
            return Ok(Some(side(c, &account, &values)?));
        }
    }
    Ok(None)
}

/// Місяць документа за замовчуванням — з дати.
pub(crate) fn month_of(date: &str) -> String {
    date.get(..7).unwrap_or_default().to_string()
}
