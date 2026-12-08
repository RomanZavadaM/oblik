//! Введення документів і їх проведення. Нові документи пишуться в ті самі таблиці,
//! що й перенесені, тому видно їх у тих самих журналах і звітах.
//!
//! Кожен рядок задає обидві сторони проводки. Які субконто має сторона, визначає
//! план рахунків, тож нові рахунки й аналітики не потребують зміни коду.
use crate::card::{entry_row, CardRow, ENTRY_COLUMNS};
use crate::goods::{self, Goods};
use crate::meta::{self, Table};
use crate::salary::{self, Salary};
use crate::sheet::{self, Payout, Sheet, Unpaid};
use crate::{check_date, hex, key, money, presentation, scaled, shown, unhex, unkey};
use oblik_storage::rusqlite::{params_from_iter, types::Value, Connection, OptionalExtension};
use oblik_storage::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Сторона, на якій стоять гроші: для таких документів оплата сама лягає на борги.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Money {
    Dt,
    Ct,
    No,
}

/// Як документ будує проводки.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Scheme {
    Money,
    Manual,
    Transfer,
    WriteOff,
    Purchase,
    Sale,
    Salary,
    Sheet,
}

#[derive(Debug, Clone, Serialize)]
pub struct Form {
    /// Внутрішня назва документа.
    pub name: &'static str,
    pub title: String,
    pub money: Money,
    pub scheme: Scheme,
    /// Реквізит шапки з рахунком грошей.
    #[serde(skip)]
    account_field: &'static str,
}

/// Документи, які можна вводити.
const FORMS: [(&str, Scheme, Money, &str); 12] = [
    (
        "ПоступлениеНаРасчетныйСчет",
        Scheme::Money,
        Money::Dt,
        "СчетБанк",
    ),
    (
        "СписаниеСРасчетногоСчета",
        Scheme::Money,
        Money::Ct,
        "СчетБанк",
    ),
    (
        "ПриходныйКассовыйОрдер",
        Scheme::Money,
        Money::Dt,
        "СчетКасса",
    ),
    (
        "РасходныйКассовыйОрдер",
        Scheme::Money,
        Money::Ct,
        "СчетКасса",
    ),
    ("ОперацияБух", Scheme::Manual, Money::No, ""),
    ("ПеремещениеТоваров", Scheme::Transfer, Money::No, ""),
    ("СписаниеТоваров", Scheme::WriteOff, Money::No, ""),
    ("ПоступлениеТоваровУслуг", Scheme::Purchase, Money::No, ""),
    ("РеализацияТоваровУслуг", Scheme::Sale, Money::No, ""),
    (salary::DOC, Scheme::Salary, Money::No, ""),
    (sheet::CASH, Scheme::Sheet, Money::No, ""),
    (sheet::BANK, Scheme::Sheet, Money::No, ""),
];

const PART: &str = "РасшифровкаПлатежа";
const INCOME_BOOK: &str = "КнигаДоходовРасходовПоЕдиномуНалогу";
const CONTRACTS: &str = "ДоговорыКонтрагентов";

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Dim {
    pub kind: String,
    /// Ключ значення; порожній — не заповнено.
    pub value: String,
    pub title: String,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Side {
    pub account: String,
    pub dims: Vec<Dim>,
    pub quantity: String,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Line {
    pub dt: Side,
    pub ct: Side,
    pub amount: String,
    pub note: String,
    /// Стаття декларації: якщо задана, рядок іде в книгу доходів.
    pub income: String,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Input {
    pub form: String,
    /// Документ, з якого зроблено копію: його реквізити, яких немає у формі, переносяться.
    pub source: String,
    /// Номер касового ордера в межах року.
    pub order: String,
    /// Заповнений лише для вже записаного документа.
    pub id: String,
    pub date: String,
    pub time: String,
    pub number: String,
    pub operation: String,
    pub comment: String,
    pub lines: Vec<Line>,
    /// Заповнюється замість `lines` для товарних документів.
    pub goods: Option<Goods>,
    /// Заповнюється замість `lines` для нарахування зарплати.
    pub salary: Option<Salary>,
    /// Заповнюється замість `lines` для відомості на виплату зарплати.
    pub sheet: Option<Sheet>,
    /// Заповнюється замість `lines` для виплати за відомостями.
    pub payout: Option<Payout>,
    /// Назви вибраних значень за їхніми ключами; лише для показу.
    pub titles: BTreeMap<String, String>,
}

#[derive(Debug, Serialize)]
pub struct Choice {
    pub value: String,
    pub title: String,
}

#[derive(Debug, Serialize)]
pub struct DimKind {
    pub id: String,
    pub title: String,
    /// Довідник значень, якщо є.
    pub catalog: String,
    /// Документ розрахунків: у грошових документах визначається сам.
    pub auto: bool,
}

#[derive(Debug, Serialize)]
pub struct Account {
    pub id: String,
    pub code: String,
    pub title: String,
    pub dims: Vec<DimKind>,
    pub quantitative: bool,
}

#[derive(Debug, Serialize)]
pub struct FormData {
    pub form: Form,
    pub accounts: Vec<Account>,
    pub operations: Vec<Choice>,
    pub articles: Vec<Choice>,
}

/// Типи документів, які можна вводити в цій базі.
pub fn forms(c: &Connection) -> Result<Vec<Form>> {
    let mut out = Vec::new();
    for (name, scheme, money, account_field) in FORMS {
        if let Some(t) = meta::table(c, name, Some("Документ"))? {
            out.push(Form {
                name,
                title: t.title,
                money,
                scheme,
                account_field,
            });
        }
    }
    Ok(out)
}

fn form(c: &Connection, name: &str) -> Result<(Form, Table)> {
    let form = forms(c)?.into_iter().find(|f| f.name == name);
    let table = meta::table(c, name, Some("Документ"))?;
    match (form, table) {
        (Some(f), Some(t)) => Ok((f, t)),
        _ => Err(Error("Такий документ вводити не можна.".into())),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Values {
    Catalog(String),
    Documents,
    Unknown,
}

/// Позначка «значень для виду не знайдено».
const NO_VALUES: &str = "-";

/// Звідки беруться значення виду субконто. Визначається один раз і запам'ятовується,
/// зокрема й відсутність значень (пошук проходить усю аналітику проводок). Позначку
/// про відсутність знімає тригер, щойно в проводках з'явиться значення цього виду.
pub(crate) fn values_of(c: &Connection, kind: &[u8]) -> Result<Values> {
    let setting = format!("субконто.{}", hex(kind));
    let known: Option<String> = c
        .prepare_cached("SELECT value FROM settings WHERE key = ?1")?
        .query_row([&setting], |r| r.get(0))
        .optional()?;
    match known.as_deref() {
        Some("") => return Ok(Values::Documents),
        Some(NO_VALUES) => return Ok(Values::Unknown),
        Some(name) => return Ok(Values::Catalog(name.into())),
        None => {}
    }
    let found = detect(c, kind)?;
    remember(c, kind, &found)?;
    Ok(found)
}

fn remember(c: &Connection, kind: &[u8], found: &Values) -> Result<()> {
    let value = match found {
        Values::Catalog(name) => name.as_str(),
        Values::Documents => "",
        Values::Unknown => NO_VALUES,
    };
    if *found == Values::Unknown {
        c.execute_batch(
            "CREATE TRIGGER IF NOT EXISTS forget_no_values AFTER INSERT ON entry_dim
             WHEN typeof(new.value) = 'blob' AND new.value <> zeroblob(16)
             BEGIN
                 DELETE FROM settings
                 WHERE key = 'субконто.' || lower(hex(new.kind)) AND value = '-';
             END;",
        )?;
    }
    c.execute(
        "INSERT OR REPLACE INTO settings (key, value) VALUES (?1, ?2)",
        (format!("субконто.{}", hex(kind)), value),
    )?;
    Ok(())
}

/// Визначає ще не відомі види разом, одним проходом по аналітиці: окремий пошук
/// для кожного виду на великій базі триває десятки секунд.
fn learn(c: &Connection, kinds: &[Vec<u8>]) -> Result<()> {
    let mut samples: BTreeMap<&[u8], Vec<Value>> = BTreeMap::new();
    for kind in kinds {
        let known: Option<i64> = c
            .prepare_cached("SELECT 1 FROM settings WHERE key = ?1")?
            .query_row([format!("субконто.{}", hex(kind))], |r| r.get(0))
            .optional()?;
        if known.is_none() {
            samples.insert(kind, Vec::new());
        }
    }
    if samples.is_empty() {
        return Ok(());
    }
    let mut q = c.prepare(
        "SELECT kind, value FROM entry_dim
         WHERE typeof(value) = 'blob' AND value <> zeroblob(16)",
    )?;
    let mut rows = q.query([])?;
    while let Some(row) = rows.next()? {
        let kind: Vec<u8> = row.get(0)?;
        if let Some(sample) = samples.get_mut(kind.as_slice()) {
            if sample.len() < SAMPLE {
                let value: Value = row.get(1)?;
                if !sample.contains(&value) {
                    sample.push(value);
                }
            }
        }
    }
    for (kind, sample) in samples {
        remember(c, kind, &lookup(c, &sample)?)?;
    }
    Ok(())
}

/// Скільки значень виду досить, щоб визначити, звідки вони.
const SAMPLE: usize = 20;

/// Визначає джерело значень за тими, що вже є в проводках.
fn detect(c: &Connection, kind: &[u8]) -> Result<Values> {
    let sample: Vec<Value> = c
        .prepare_cached(
            "SELECT DISTINCT value FROM entry_dim
             WHERE kind = ?1 AND typeof(value) = 'blob' AND value <> zeroblob(16) LIMIT 20",
        )?
        .query_map([kind], |r| r.get(0))?
        .collect::<std::result::Result<_, _>>()?;
    lookup(c, &sample)
}

/// У якому довіднику чи серед яких документів лежать ці значення.
fn lookup(c: &Connection, sample: &[Value]) -> Result<Values> {
    if sample.is_empty() {
        return Ok(Values::Unknown);
    }
    let marks = vec!["?"; sample.len()].join(",");
    for (kinds, documents) in [
        (
            &["Довідник", "План видів характеристик", "План рахунків"][..],
            false,
        ),
        (&["Документ"][..], true),
    ] {
        for (name, t) in meta::of_kinds(c, kinds)? {
            if t.column("ID").is_none() {
                continue;
            }
            let found = c
                .query_row(
                    &format!(
                        "SELECT 1 FROM t{} WHERE {} IN ({marks}) LIMIT 1",
                        t.id,
                        t.sql("ID")
                    ),
                    params_from_iter(sample),
                    |_| Ok(()),
                )
                .optional()?;
            if found.is_some() {
                return Ok(if documents {
                    Values::Documents
                } else {
                    Values::Catalog(name)
                });
            }
        }
    }
    Ok(Values::Unknown)
}

/// Таблиця видів субконто того плану рахунків, де є цей рахунок. Планів буває
/// кілька (бухгалтерський і податковий), тому брати перший-ліпший не можна.
pub(crate) fn dim_table(c: &Connection, account: &[u8]) -> Result<Option<i64>> {
    let mut q = c.prepare(
        "SELECT t.id FROM src_table t JOIN src_column k ON k.table_id = t.id
         WHERE k.field = 'DimKind' AND t.sql_name LIKE 'Acc%' ORDER BY t.id",
    )?;
    let tables: Vec<i64> = q
        .query_map([], |r| r.get(0))?
        .collect::<std::result::Result<_, _>>()?;
    for id in &tables {
        let t = meta::by_id(c, *id, String::new())?;
        let found: Option<i64> = c
            .query_row(
                &format!("SELECT 1 FROM t{id} WHERE {} = ?1 LIMIT 1", t.sql("_Owner")),
                [account],
                |r| r.get(0),
            )
            .optional()?;
        if found.is_some() {
            return Ok(Some(*id));
        }
    }
    Ok(tables.first().copied())
}

/// Види субконто рахунку по порядку.
pub(crate) fn kinds_of(c: &Connection, account: &[u8]) -> Result<Vec<Vec<u8>>> {
    let Some(id) = dim_table(c, account)? else {
        return Ok(Vec::new());
    };
    let t = meta::by_id(c, id, String::new())?;
    let mut q = c.prepare(&format!(
        "SELECT {} FROM t{id} WHERE {} = ?1 ORDER BY {}",
        t.sql("DimKind"),
        t.sql("_Owner"),
        t.sql("LineNo")
    ))?;
    let kinds = q
        .query_map([account], |r| r.get(0))?
        .collect::<std::result::Result<_, _>>()?;
    Ok(kinds)
}

/// Значення реквізиту в рахунку плану рахунків.
fn account_flag(c: &Connection, account: &[u8], name: &str) -> Result<bool> {
    flag_in(c, &charts(c)?, account, name)
}

fn charts(c: &Connection) -> Result<Vec<(String, Table)>> {
    meta::of_kinds(c, &["План рахунків"])
}

fn flag_in(c: &Connection, charts: &[(String, Table)], account: &[u8], name: &str) -> Result<bool> {
    let mut found = false;
    for (_, t) in charts {
        if t.column(name).is_some() {
            found |= c
                .query_row(
                    &format!(
                        "SELECT {} FROM t{} WHERE {} = ?1",
                        t.sql(name),
                        t.id,
                        t.sql("ID")
                    ),
                    [account],
                    |r| r.get::<_, Option<i64>>(0),
                )
                .optional()?
                .flatten()
                == Some(1);
        }
    }
    Ok(found)
}

fn accounts(c: &Connection) -> Result<Vec<Account>> {
    let found: Vec<(Vec<u8>, String, String)> = c
        .prepare("SELECT id, code, title FROM account ORDER BY ord, code")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<std::result::Result<_, _>>()?;
    let charts = charts(c)?;
    let mut usable = Vec::new();
    for (id, code, title) in found {
        if !flag_in(c, &charts, &id, "ЗапретитьИспользоватьВПроводках")?
        {
            let kinds = kinds_of(c, &id)?;
            usable.push((id, code, title, kinds));
        }
    }
    let every: Vec<Vec<u8>> = usable.iter().flat_map(|a| a.3.clone()).collect();
    learn(c, &every)?;
    let mut known: Vec<(Vec<u8>, Values)> = Vec::new();
    let mut out = Vec::new();
    for (id, code, title, kinds) in usable {
        let mut dims = Vec::new();
        for kind in kinds {
            let source = match known.iter().find(|(k, _)| *k == kind) {
                Some((_, v)) => v.clone(),
                None => {
                    let v = values_of(c, &kind)?;
                    known.push((kind.clone(), v.clone()));
                    v
                }
            };
            dims.push(DimKind {
                id: hex(&kind),
                title: presentation(c, &kind)?,
                auto: source == Values::Documents,
                catalog: match source {
                    Values::Catalog(name) => name,
                    _ => String::new(),
                },
            });
        }
        out.push(Account {
            quantitative: flag_in(c, &charts, &id, "Количественный")?,
            id: hex(&id),
            code,
            title,
            dims,
        });
    }
    Ok(out)
}

/// Різні значення реквізиту з їхніми назвами.
fn used(c: &Connection, t: &Table, name: &str) -> Result<Vec<Choice>> {
    if t.column(name).is_none() {
        return Ok(Vec::new());
    }
    let found: Vec<Vec<u8>> = c
        .prepare(&format!(
            "SELECT DISTINCT {0} FROM t{1} WHERE typeof({0}) = 'blob'",
            t.sql(name),
            t.id
        ))?
        .query_map([], |r| r.get(0))?
        .collect::<std::result::Result<_, _>>()?;
    let mut out = Vec::new();
    for id in found {
        if id.iter().any(|b| *b != 0) {
            out.push(Choice {
                title: presentation(c, &id)?,
                value: hex(&id),
            });
        }
    }
    out.sort_by_cached_key(|c| c.title.to_lowercase());
    Ok(out)
}

pub fn form_data(c: &Connection, name: &str) -> Result<FormData> {
    index(c)?;
    let (form, table) = form(c, name)?;
    let articles = match meta::table(c, INCOME_BOOK, None)? {
        Some(book) => used(c, &book, "Статья")?,
        None => Vec::new(),
    };
    Ok(FormData {
        accounts: accounts(c)?,
        operations: used(c, &table, "ВидОперации")?,
        articles,
        form,
    })
}

/// Значення для вибору. `kind` — вид субконто або внутрішня назва довідника;
/// `owner` обмежує, наприклад, договори контрагентом.
pub fn values(c: &Connection, kind: &str, search: &str, owner: &str) -> Result<Vec<Choice>> {
    const LIMIT: usize = 100;
    index(c)?;
    let needle = search.trim().to_lowercase();
    let mut found: Vec<Vec<u8>> = Vec::new();
    let (source, kind) = match unhex(kind) {
        Ok(kind) => (values_of(c, &kind)?, kind),
        Err(_) => (Values::Catalog(kind.into()), Vec::new()),
    };
    match source {
        Values::Catalog(name) => {
            // види нарахувань і утримань звуться так само, як регістри
            let t = match meta::table(c, &name, Some("План видів розрахунку"))? {
                Some(t) => Some(t),
                None => meta::table(c, &name, None)?,
            }
            .ok_or_else(|| Error("Довідника немає в базі.".into()))?;
            let mut sql = format!("SELECT {} FROM t{} WHERE 1", t.sql("ID"), t.id);
            // позначені на вилучення та групи не пропонуються
            if t.column("Marked").is_some() {
                sql.push_str(&format!(" AND ifnull({}, 0) = 0", t.sql("Marked")));
            }
            if t.column("Folder").is_some() {
                sql.push_str(&format!(" AND ifnull({}, 1) = 1", t.sql("Folder")));
            }
            let mut params = Vec::new();
            if !owner.is_empty() && t.column("OwnerID").is_some() {
                sql.push_str(&format!(" AND {} = ?1", t.sql("OwnerID")));
                params.push(unkey(owner)?);
            }
            for id in c
                .prepare(&sql)?
                .query_map(params_from_iter(params), |r| r.get(0))?
            {
                found.push(id?);
            }
        }
        _ => {
            for id in c
                .prepare(
                    "SELECT DISTINCT value FROM entry_dim
                     WHERE kind = ?1 AND typeof(value) = 'blob' LIMIT 5000",
                )?
                .query_map([&kind], |r| r.get(0))?
            {
                found.push(id?);
            }
        }
    }
    let mut out = Vec::new();
    for id in found {
        let title = presentation(c, &id)?;
        if id.iter().any(|b| *b != 0) && title.to_lowercase().contains(&needle) {
            out.push(Choice {
                value: format!("b{}", hex(&id)),
                title,
            });
        }
    }
    out.sort_by_cached_key(|c| c.title.to_lowercase());
    out.truncate(LIMIT);
    Ok(out)
}

/// `1 234,5` → 123450 для двох знаків.
pub(crate) fn parse_scaled(text: &str, scale: u32) -> Result<i64> {
    let bad = || Error(format!("Неправильне число: «{text}»."));
    let clean: String = text
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| if c == ',' { '.' } else { c })
        .collect();
    if clean.is_empty() {
        return Ok(0);
    }
    let (sign, digits) = match clean.strip_prefix('-') {
        Some(rest) => (-1, rest),
        None => (1, clean.as_str()),
    };
    let (whole, part) = digits.split_once('.').unwrap_or((digits, ""));
    if (whole.is_empty() && part.is_empty())
        || part.len() > scale as usize
        || whole.len() > 12
        || !whole
            .bytes()
            .chain(part.bytes())
            .all(|b| b.is_ascii_digit())
    {
        return Err(bad());
    }
    let number: i64 = format!("{whole}{part:0<width$}", width = scale as usize)
        .parse()
        .map_err(|_| bad())?;
    Ok(sign * number)
}

fn blob(text: &str) -> Result<Option<Vec<u8>>> {
    Ok(match text {
        "" => None,
        _ => match unkey(text)? {
            Value::Blob(b) => Some(b),
            _ => None,
        },
    })
}

/// Сторона проводки, готова до запису.
#[derive(Clone)]
pub(crate) struct Posting {
    pub account: Vec<u8>,
    /// (вид, значення, джерело значень)
    pub dims: Vec<(Vec<u8>, Value, Values)>,
    pub quantity: Option<i64>,
    /// Податкове призначення (лише в товарних проводках).
    pub tax: Value,
}

impl Posting {
    pub fn new(c: &Connection, side: &Side) -> Result<Self> {
        if side.account.is_empty() {
            return Err(Error("У кожному рядку потрібні рахунки.".into()));
        }
        let account = unhex(&side.account)?;
        let known: Option<String> = c
            .query_row("SELECT code FROM account WHERE id = ?1", [&account], |r| {
                r.get(0)
            })
            .optional()?;
        let Some(code) = known else {
            return Err(Error("Такого рахунку немає.".into()));
        };
        if account_flag(c, &account, "ЗапретитьИспользоватьВПроводках")?
        {
            return Err(Error(format!(
                "Рахунок {code} не можна використовувати в проводках."
            )));
        }
        let mut dims = Vec::new();
        for kind in kinds_of(c, &account)? {
            let id = hex(&kind);
            let value = match side.dims.iter().find(|d| d.kind == id) {
                Some(d) if !d.value.is_empty() => unkey(&d.value)?,
                _ => Value::Null,
            };
            let source = values_of(c, &kind)?;
            dims.push((kind, value, source));
        }
        let quantity = match side.quantity.trim() {
            "" => None,
            q => Some(parse_scaled(q, 3)?),
        };
        Ok(Posting {
            account,
            dims,
            quantity,
            tax: Value::Null,
        })
    }

    /// Значення субконто з заданого довідника.
    pub fn value(&self, catalog: &str) -> Value {
        self.dims
            .iter()
            .find(|(_, _, source)| matches!(source, Values::Catalog(n) if n == catalog))
            .map_or(Value::Null, |(_, v, _)| v.clone())
    }
}

/// Чи ведуться за договором розрахунки по кожному документу окремо.
fn by_documents(c: &Connection, contract: &Value) -> Result<bool> {
    let Some(t) = meta::table(c, CONTRACTS, None)? else {
        return Ok(false);
    };
    let mode: Option<Option<Vec<u8>>> = c
        .query_row(
            &format!(
                "SELECT {} FROM t{} WHERE {} = ?1",
                t.sql("ВедениеВзаиморасчетов"),
                t.id,
                t.sql("ID")
            ),
            [contract],
            |r| r.get(0),
        )
        .optional()?;
    Ok(match mode.flatten() {
        Some(id) => presentation(c, &id)?.contains("документ"),
        None => false,
    })
}

/// Ділить суму по боргах договору, починаючи з найстарішого; решта — на сам платіж.
/// `side` — сторона, на яку пишеться рахунок розрахунків (0 — Дт, 1 — Кт).
/// `since` — старіші за цю дату залишки не зараховуються; порожньо — без обмеження.
#[allow(clippy::too_many_arguments)]
pub(crate) fn settle(
    c: &Connection,
    posting: &Posting,
    at: usize,
    side: i64,
    period: &str,
    amount: i64,
    own: &[u8],
    since: &str,
) -> Result<Vec<(Value, i64)>> {
    let own = Value::Blob(own.to_vec());
    let contract = posting.value(CONTRACTS);
    if amount <= 0 || contract == Value::Null || by_documents(c, &contract)? {
        return Ok(vec![(own, amount)]);
    }
    let contract_kind = posting
        .dims
        .iter()
        .find(|(_, _, s)| matches!(s, Values::Catalog(n) if n == CONTRACTS))
        .map(|(k, ..)| k.clone())
        .unwrap_or_default();
    // (документ, залишок зі знаком Дт мінус Кт, дата першого руху)
    let mut debts: Vec<(Value, i64, String)> = Vec::new();
    for (column, dim_side, sign) in [("dt", 0, 1i64), ("ct", 1, -1)] {
        let mut q = c.prepare(&format!(
            "SELECT s.value, sum(e.amount), min(e.period) FROM entry e
             JOIN entry_dim k ON k.doc IS e.doc AND k.line = e.line AND k.side = {dim_side}
                 AND k.kind = ?2 AND k.value = ?3
             JOIN entry_dim s ON s.doc IS e.doc AND s.line = e.line AND s.side = {dim_side}
                 AND s.kind = ?4
             WHERE e.{column} = ?1 AND e.active = 1 AND e.period <= ?5
             GROUP BY s.value"
        ))?;
        let mut found = q.query((
            &posting.account,
            &contract_kind,
            &contract,
            &posting.dims[at].0,
            period,
        ))?;
        while let Some(r) = found.next()? {
            let (value, sum, first): (Value, i64, String) = (r.get(0)?, r.get(1)?, r.get(2)?);
            match debts.iter_mut().find(|d| d.0 == value) {
                Some(d) => {
                    d.1 += sign * sum;
                    if first < d.2 {
                        d.2 = first;
                    }
                }
                None => debts.push((value, sign * sum, first)),
            }
        }
    }
    // платіж по Кт гасить дебетові залишки, по Дт — кредитові
    let want = if side == 1 { 1 } else { -1 };
    debts.retain(|d| d.1 * want > 0 && d.0 != Value::Null && d.2.as_str() >= since);
    debts.sort_by(|a, b| a.2.cmp(&b.2));
    let mut rest = amount;
    let mut out = Vec::new();
    for (document, balance, _) in debts {
        if rest == 0 {
            break;
        }
        let part = rest.min(balance.abs());
        out.push((document, part));
        rest -= part;
    }
    if rest > 0 {
        out.push((own, rest));
    }
    Ok(out)
}

/// Рядок проводки наявного документа: номер, Дт, Кт, сума, кількості, зміст.
type Entry = (i64, Vec<u8>, Vec<u8>, i64, Option<i64>, Option<i64>, String);

/// Індекси для запису й пошуку документів; створюються за першої потреби.
fn index(c: &Connection) -> Result<()> {
    c.execute_batch(
        // індекс entry_dim за видом свідомо не створюється: він збиває планувальник з'єднань
        "CREATE INDEX IF NOT EXISTS entry_doc ON entry (doc, line);",
    )?;
    for (name, ..) in FORMS {
        if let Some(t) = meta::table(c, name, Some("Документ"))? {
            t.index(c, "ID")?;
            t.index(c, "Date_Time")?;
        }
        if let Some(t) = meta::table(c, &format!("{name}.{PART}"), None)? {
            t.index(c, "_Owner")?;
        }
    }
    if let Some(t) = meta::table(c, INCOME_BOOK, None)? {
        t.index(c, "Recorder")?;
    }
    Ok(())
}

/// Прибирає все, що записав документ.
fn remove(c: &Connection, table: &Table, id: &[u8]) -> Result<()> {
    let value = Value::Blob(id.to_vec());
    let parts: Vec<String> = c
        .prepare(
            "SELECT p.name FROM src_table p JOIN src_table d ON d.id = ?1
             WHERE p.name LIKE d.name || '.%'",
        )?
        .query_map([table.id], |r| r.get(0))?
        .collect::<std::result::Result<_, _>>()?;
    for name in parts {
        if let Some(part) = meta::table(c, &name, None)? {
            part.delete(c, "_Owner", &value)?;
        }
    }
    // рухи документа в усіх регістрах
    for (_, register) in meta::of_kinds(
        c,
        &[
            "Регістр відомостей",
            "Регістр накопичення",
            "Регістр розрахунку",
        ],
    )? {
        if register.column("Recorder").is_some() {
            register.index(c, "Recorder")?;
            register.delete_if_any(c, "Recorder", &value)?;
        }
    }
    table.delete(c, "ID", &value)?;
    for sql in [
        "DELETE FROM entry_dim WHERE doc = ?1",
        "DELETE FROM entry WHERE doc = ?1",
        "DELETE FROM ref WHERE id = ?1",
        "DELETE FROM own_doc WHERE id = ?1",
        "DELETE FROM object WHERE id = ?1",
    ] {
        c.execute(sql, [id])?;
    }
    Ok(())
}

/// Реквізит з останнього документа того ж виду: організація, валюта тощо.
pub(crate) fn usual(c: &Connection, table: &Table, name: &str) -> Result<Value> {
    if table.column(name).is_none() {
        return Ok(Value::Null);
    }
    Ok(c.query_row(
        &format!(
            "SELECT {0} FROM t{1} WHERE {0} IS NOT NULL ORDER BY {2} DESC LIMIT 1",
            table.sql(name),
            table.id,
            table.sql("Date_Time")
        ),
        [],
        |r| r.get(0),
    )
    .optional()?
    .unwrap_or(Value::Null))
}

/// Наступний номер за останнім документом.
fn next_number(c: &Connection, table: &Table, period: &str) -> Result<String> {
    let last = match usual(c, table, "Number")? {
        Value::Text(t) => t.trim_end().to_string(),
        _ => String::new(),
    };
    let digits = last.len() - last.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    let (head, tail) = last.split_at(last.len() - digits);
    let mut top = tail.parse::<u64>().unwrap_or(0);
    // найбільший номер з тим самим префіксом у році документа
    let year = period.get(..4).unwrap_or_default();
    let mut query = c.prepare(&format!(
        "SELECT {} FROM t{} WHERE substr({}, 1, 4) = ?1",
        table.sql("Number"),
        table.id,
        table.sql("Date_Time")
    ))?;
    let mut rows = query.query([year])?;
    let mut in_year = None;
    while let Some(r) = rows.next()? {
        let number: String = r.get::<_, Option<String>>(0)?.unwrap_or_default();
        if let Some(n) = number.trim_end().strip_prefix(head) {
            if let Ok(n) = n.parse::<u64>() {
                in_year = in_year.max(Some(n));
            }
        }
    }
    if let Some(n) = in_year {
        top = n;
    }
    Ok(format!("{head}{:0>width$}", top + 1, width = digits.max(1)))
}

/// Додає проводку з аналітикою обох сторін.
#[allow(clippy::too_many_arguments)]
pub(crate) fn entry(
    c: &Connection,
    period: &str,
    id: &[u8],
    line: i64,
    dt: &Posting,
    ct: &Posting,
    amount: i64,
    organization: &Value,
    note: &str,
) -> Result<()> {
    c.execute(
        "INSERT INTO entry
             (period, doc, line, dt, ct, amount, qty_dt, qty_ct, org, note, active, tax_dt, tax_ct)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 1, ?11, ?12)",
        (
            period,
            id,
            line,
            &dt.account,
            &ct.account,
            amount,
            dt.quantity,
            ct.quantity,
            organization,
            note,
            &dt.tax,
            &ct.tax,
        ),
    )?;
    for (side, posting) in [(0i64, dt), (1, ct)] {
        for (kind, value, _) in &posting.dims {
            c.execute(
                "INSERT INTO entry_dim (doc, line, side, kind, value) VALUES (?1, ?2, ?3, ?4, ?5)",
                (id, line, side, kind, value),
            )?;
        }
    }
    Ok(())
}

/// Записує документ і проводить його в межах відкритої транзакції.
fn write(c: &Connection, input: &Input, id: &[u8]) -> Result<()> {
    index(c)?;
    let (form, table) = form(c, &input.form)?;
    check_date(&input.date).map_err(|_| Error("Вкажіть дату документа.".into()))?;
    let time = match input.time.as_str() {
        "" => "12:00:00",
        t if t.len() == 8 && t.bytes().all(|b| b.is_ascii_digit() || b == b':') => t,
        _ => return Err(Error("Неправильний час.".into())),
    };
    let period = format!("{} {time}", input.date);
    if matches!(
        form.scheme,
        Scheme::Transfer | Scheme::WriteOff | Scheme::Purchase | Scheme::Sale
    ) {
        let number = match input.number.trim() {
            "" => next_number(c, &table, &period)?,
            n => n.to_string(),
        };
        let header = goods::post(c, &form, &table, input, id, &period)?;
        return finish(c, &form, &table, input, id, &period, &number, header);
    }
    if form.scheme == Scheme::Salary {
        let number = match input.number.trim() {
            "" => next_number(c, &table, &period)?,
            n => n.to_string(),
        };
        let filled = input
            .salary
            .as_ref()
            .ok_or_else(|| Error("Додайте хоча б один рядок.".into()))?;
        let header = salary::post(c, filled, &period, &number, id)?;
        return finish(c, &form, &table, input, id, &period, &number, header);
    }
    if form.scheme == Scheme::Sheet {
        let number = match input.number.trim() {
            "" => next_number(c, &table, &period)?,
            n => n.to_string(),
        };
        let filled = input
            .sheet
            .as_ref()
            .ok_or_else(|| Error("Додайте хоча б один рядок.".into()))?;
        let header = sheet::post(c, form.name, filled, &period, id)?;
        return finish(c, &form, &table, input, id, &period, &number, header);
    }
    if let Some(payout) = &input.payout {
        if form.money != Money::Ct {
            return Err(Error(
                "Виплата за відомостями — лише видатковий документ.".into(),
            ));
        }
        let number = match input.number.trim() {
            "" => next_number(c, &table, &period)?,
            n => n.to_string(),
        };
        let operation = match input.operation.as_str() {
            "" => Value::Null,
            o => Value::Blob(unhex(o)?),
        };
        let organization = usual(c, &table, "Организация")?;
        let mut header = sheet::pay(c, form.name, payout, &period, id, &organization)?;
        header.extend([
            ("ВидОперации", operation),
            ("Организация", organization),
            ("ВалютаДокумента", usual(c, &table, "ВалютаДокумента")?),
            (form.account_field, Value::Blob(unhex(&payout.account)?)),
        ]);
        return finish(c, &form, &table, input, id, &period, &number, header);
    }
    if input.lines.is_empty() {
        return Err(Error("Додайте хоча б один рядок.".into()));
    }
    let number = match input.number.trim() {
        "" => next_number(c, &table, &period)?,
        n => n.to_string(),
    };
    let operation = match input.operation.as_str() {
        "" => None,
        o => Some(unhex(o)?),
    };
    let operation_title = match &operation {
        Some(o) => presentation(c, o)?,
        None => String::new(),
    };
    let organization = usual(c, &table, "Организация")?;
    let book = meta::table(c, INCOME_BOOK, None)?;
    let part = meta::table(c, &format!("{}.{PART}", form.name), None)?;
    let optional = |v: Option<Vec<u8>>| v.map_or(Value::Null, Value::Blob);
    let doc = Value::Blob(id.to_vec());

    let mut total = 0i64;
    let mut entry_line = 0i64;
    let mut first: Option<(Posting, Posting)> = None;
    for (index, line) in input.lines.iter().enumerate() {
        let amount = parse_scaled(&line.amount, 2)?;
        if amount == 0 {
            return Err(Error(format!("Рядок {}: вкажіть суму.", index + 1)));
        }
        total += amount;
        let dt = Posting::new(c, &line.dt)?;
        let ct = Posting::new(c, &line.ct)?;
        first.get_or_insert_with(|| (dt.clone(), ct.clone()));
        // сторона розрахунків — протилежна грошовій
        let other = match form.money {
            Money::Dt => Some((&ct, 1i64)),
            Money::Ct => Some((&dt, 0)),
            Money::No => None,
        };
        let auto = other.and_then(|(posting, side)| {
            posting
                .dims
                .iter()
                .position(|(_, v, s)| *s == Values::Documents && *v == Value::Null)
                .map(|at| (posting, at, side))
        });
        let split = match auto {
            Some((posting, at, side)) => settle(c, posting, at, side, &period, amount, id, "")?
                .into_iter()
                .map(|(d, sum)| (Some((side, at, d)), sum))
                .collect(),
            None => vec![(None, amount)],
        };
        let note = match line.note.trim() {
            "" => operation_title.clone(),
            n => n.to_string(),
        };
        for (settled, sum) in split {
            entry_line += 1;
            let (mut dt, mut ct) = (dt.clone(), ct.clone());
            if let Some((side, at, document)) = settled {
                let posting = if side == 0 { &mut dt } else { &mut ct };
                posting.dims[at].1 = document;
            }
            entry(
                c,
                &period,
                id,
                entry_line,
                &dt,
                &ct,
                sum,
                &organization,
                &note,
            )?;
        }
        let number_of_line = index as i64 + 1;
        if let (Some(part), Some((posting, _))) = (&part, other) {
            let contract = posting.value(CONTRACTS);
            if contract != Value::Null {
                part.insert(
                    c,
                    vec![
                        ("_Owner", doc.clone()),
                        ("LineNo", Value::Integer(number_of_line)),
                        ("ДоговорКонтрагента", contract),
                        ("СуммаПлатежа", Value::Integer(amount)),
                        ("СуммаВзаиморасчетов", Value::Integer(amount)),
                        ("КурсВзаиморасчетов", Value::Integer(10_000)),
                        ("КратностьВзаиморасчетов", Value::Integer(1)),
                        (
                            "СчетУчетаРасчетовСКонтрагентом",
                            Value::Blob(posting.account.clone()),
                        ),
                        (
                            "СтатьяДекларацииПоЕдиномуНалогу",
                            optional(blob(&line.income)?),
                        ),
                    ],
                )?;
            }
        }
        if let (Some(book), Some(article)) = (&book, blob(&line.income)?) {
            let sign = match form.money {
                Money::Dt => 1,
                Money::Ct => -1,
                Money::No => {
                    return Err(Error(
                        "У книгу доходів пишуть лише касові та банківські документи.".into(),
                    ))
                }
            };
            book.insert(
                c,
                vec![
                    ("Period", Value::Text(period.clone())),
                    ("Recorder", doc.clone()),
                    ("LineNo", Value::Integer(number_of_line)),
                    ("Active", Value::Integer(1)),
                    ("Организация", organization.clone()),
                    ("Статья", Value::Blob(article)),
                    ("Сумма", Value::Integer(sign * amount)),
                ],
            )?;
        }
    }

    let (dt, ct) = first.ok_or_else(|| Error("Додайте хоча б один рядок.".into()))?;
    let (cash, other) = match form.money {
        Money::Ct => (&ct, &dt),
        _ => (&dt, &ct),
    };
    let mut header = vec![("ВидОперации", optional(operation))];
    header.push(("Организация", organization));
    if form.money == Money::No {
        header.push(("СуммаОперации", Value::Integer(total)));
        header.push(("Содержание", Value::Text(input.comment.clone())));
    } else {
        header.extend([
            ("СуммаДокумента", Value::Integer(total)),
            ("ВалютаДокумента", usual(c, &table, "ВалютаДокумента")?),
            (form.account_field, Value::Blob(cash.account.clone())),
            ("СчетОрганизации", cash.value("БанковскиеСчета")),
            (
                "СтатьяДвиженияДенежныхСредств",
                cash.value("СтатьиДвиженияДенежныхСредств"),
            ),
            ("Контрагент", other.value("Контрагенты")),
            ("ДоговорКонтрагента", other.value(CONTRACTS)),
            (
                "СчетУчетаРасчетовСКонтрагентом",
                Value::Blob(other.account.clone()),
            ),
        ]);
    }
    finish(c, &form, &table, input, id, &period, &number, header)
}

/// Спільна частина запису: шапка, назва посилання та введене користувачем.
#[allow(clippy::too_many_arguments)]
fn finish(
    c: &Connection,
    form: &Form,
    table: &Table,
    input: &Input,
    id: &[u8],
    period: &str,
    number: &str,
    mut header: Vec<(&str, Value)>,
) -> Result<()> {
    header.extend([
        ("ID", Value::Blob(id.to_vec())),
        ("Marked", Value::Integer(0)),
        ("Date_Time", Value::Text(period.into())),
        (
            "NumberPrefix",
            Value::Text(format!("{}-01-01 00:00:00", &input.date[..4])),
        ),
        ("Number", Value::Text(number.into())),
        ("Posted", Value::Integer(1)),
        ("Комментарий", Value::Text(input.comment.clone())),
    ]);
    table.insert(c, header)?;
    c.execute(
        "INSERT OR REPLACE INTO object (id, table_id) VALUES (?1, ?2)",
        (id, table.id),
    )?;
    c.execute(
        "INSERT OR REPLACE INTO ref (id, text) VALUES (?1, ?2)",
        (
            id,
            format!(
                "{} №{number} від {}",
                table.title,
                crate::date_ua(&input.date)
            ),
        ),
    )?;
    let order = carry(c, table, input, id, &input.date)?;
    let stored = Input {
        order,
        id: hex(id),
        number: number.into(),
        titles: BTreeMap::new(),
        ..input.clone()
    };
    let json = serde_json::to_string(&stored).map_err(|e| Error(e.to_string()))?;
    c.execute(
        "INSERT INTO own_doc (id, form, input, saved) VALUES (?1, ?2, ?3, datetime('now'))",
        (id, form.name, json),
    )?;
    Ok(())
}

/// Реквізити шапки, яких немає у формі введення.
const CARRIED: &[&str] = &[
    "ПринятоОт",
    "Выдать",
    "Основание",
    "Приложение",
    "Ответственный",
    "СчетОрганизации",
    "НазначениеДенежныхСредств",
];

/// Переносить у копію реквізити з документа-зразка й дає касовому ордеру
/// наступний номер у межах року. Повертає цей номер.
fn carry(c: &Connection, t: &Table, input: &Input, id: &[u8], date: &str) -> Result<String> {
    let key = t.sql("ID");
    if !input.source.is_empty() {
        let source = unhex(&input.source)?;
        for name in CARRIED {
            if t.column(name).is_some() {
                let column = t.sql(name);
                c.execute(
                    &format!(
                        "UPDATE t{0} SET {column} =
                             (SELECT {column} FROM t{0} WHERE {key} = ?2)
                         WHERE {key} = ?1 AND ({column} IS NULL OR {column} = ''
                             OR {column} = zeroblob(16))",
                        t.id
                    ),
                    (id, &source),
                )?;
            }
        }
    }
    if t.column("НомерОрдера").is_none() {
        return Ok(String::new());
    }
    let column = t.sql("НомерОрдера");
    let order = match input.order.as_str() {
        "" => c.query_row(
            &format!(
                "SELECT CAST(ifnull(max(CAST({column} AS INTEGER)), 0) + 1 AS TEXT) FROM t{}
                 WHERE substr({}, 1, 4) = substr(?2, 1, 4) AND {key} <> ?1",
                t.id,
                t.sql("Date_Time")
            ),
            (id, date),
            |r| r.get::<_, String>(0),
        )?,
        kept => kept.to_string(),
    };
    c.execute(
        &format!("UPDATE t{} SET {column} = ?2 WHERE {key} = ?1", t.id),
        (id, &order),
    )?;
    Ok(order)
}

/// Введений у програмі документ, придатний для редагування.
pub fn own(c: &Connection, id: &str) -> Result<Option<Input>> {
    let json: Option<String> = c
        .query_row(
            "SELECT input FROM own_doc WHERE id = ?1",
            [unhex(id)?],
            |r| r.get(0),
        )
        .optional()?;
    let Some(json) = json else {
        return Ok(None);
    };
    let mut input: Input = serde_json::from_str(&json).map_err(|e| Error(e.to_string()))?;
    for line in &mut input.lines {
        for side in [&mut line.dt, &mut line.ct] {
            for dim in &mut side.dims {
                if !dim.value.is_empty() {
                    let value = unkey(&dim.value)?;
                    dim.title = shown(c, (&value).into())?;
                }
            }
        }
    }
    if let Some(goods) = &input.goods {
        input.titles = goods::titles(c, goods)?;
    }
    Ok(Some(input))
}

fn new_id(c: &Connection) -> Result<Vec<u8>> {
    Ok(c.query_row("SELECT randomblob(16)", [], |r| r.get(0))?)
}

/// Дата, по яку включно зміни заборонені; порожня — заборони немає.
pub fn lock(c: &Connection) -> Result<String> {
    Ok(
        c.query_row("SELECT value FROM settings WHERE key = 'lock'", [], |r| {
            r.get(0)
        })
        .optional()?
        .unwrap_or_default(),
    )
}

pub fn set_lock(c: &Connection, date: &str) -> Result<()> {
    if !date.is_empty() {
        check_date(date)?;
    }
    c.execute(
        "INSERT OR REPLACE INTO settings (key, value) VALUES ('lock', ?1)",
        [date],
    )?;
    Ok(())
}

fn open_period(c: &Connection, date: &str) -> Result<()> {
    let lock = lock(c)?;
    if !lock.is_empty() && date <= lock.as_str() {
        return Err(Error(format!(
            "Період по {} закритий для змін.",
            crate::date_ua(&lock)
        )));
    }
    Ok(())
}

/// Записує новий документ або переписує введений раніше. Повертає ідентифікатор.
pub fn save(c: &Connection, input: &Input) -> Result<String> {
    goods::taxes(c)?;
    let tx = c.unchecked_transaction()?;
    open_period(&tx, &input.date)?;
    let mut input = input.clone();
    let id = if input.id.is_empty() {
        new_id(&tx)?
    } else {
        let id = unhex(&input.id)?;
        let old = own(&tx, &input.id)?.ok_or_else(|| {
            Error("Змінювати можна лише документи, введені в цій програмі.".into())
        })?;
        open_period(&tx, &old.date)?;
        if old.form != input.form {
            return Err(Error("Вид документа не змінюється.".into()));
        }
        if input.number.trim().is_empty() {
            input.number = old.number;
        }
        remove(&tx, &form(&tx, &old.form)?.1, &id)?;
        id
    };
    write(&tx, &input, &id)?;
    tx.commit()?;
    Ok(hex(&id))
}

pub fn delete(c: &Connection, id: &str) -> Result<()> {
    let tx = c.unchecked_transaction()?;
    let input = own(&tx, id)?
        .ok_or_else(|| Error("Вилучати можна лише документи, введені в цій програмі.".into()))?;
    open_period(&tx, &input.date)?;
    remove(&tx, &form(&tx, &input.form)?.1, &unhex(id)?)?;
    // правки друкованих форм переживають перезапис документа, але не його вилучення
    tx.execute("DELETE FROM print_edit WHERE doc = ?1", [unhex(id)?])?;
    tx.commit()?;
    Ok(())
}

/// Записує документ, введений в іншій копії бази, з тим самим ідентифікатором і номером.
pub(crate) fn restore(c: &Connection, input: &Input) -> Result<()> {
    goods::taxes(c)?;
    let tx = c.unchecked_transaction()?;
    open_period(&tx, &input.date)?;
    write(&tx, input, &unhex(&input.id)?)?;
    tx.commit()?;
    Ok(())
}

/// Чи є вже в `to` такий самий з виду документ: той самий запис, або того ж дня на ту ж суму
/// (де суми в шапці немає — того ж дня).
pub(crate) fn similar(from: &Connection, to: &Connection, input: &Input) -> Result<bool> {
    let id = Value::Blob(unhex(&input.id)?);
    let (_, old) = form(from, &input.form)?;
    let (_, new) = form(to, &input.form)?;
    if !new.rows(to, "ID", &id)?.is_empty() {
        return Ok(true);
    }
    let Some(header) = old.rows(from, "ID", &id)?.into_iter().next() else {
        return Ok(false);
    };
    let mut sql = format!(
        "SELECT count(*) FROM t{} WHERE substr({}, 1, 10) = ?1",
        new.id,
        new.sql("Date_Time")
    );
    if new.column("Marked").is_some() {
        sql.push_str(&format!(" AND ifnull({}, 0) = 0", new.sql("Marked")));
    }
    let mut params = vec![Value::Text(input.date.clone())];
    for name in ["СуммаДокумента", "СуммаОперации"] {
        if let (Some(_), Some(sum)) = (new.column(name), header.get(name)) {
            if *sum != Value::Null {
                params.push(sum.clone());
                sql.push_str(&format!(" AND {} = ?{}", new.sql(name), params.len()));
            }
        }
    }
    let found: i64 = to.query_row(
        &sql,
        oblik_storage::rusqlite::params_from_iter(params),
        |r| r.get(0),
    )?;
    Ok(found > 0)
}

/// Проводки, які зробив би документ. Нічого не записує.
/// Якщо `instead` — наявний документ, його власні рухи не враховуються.
pub fn preview(c: &Connection, input: &Input, instead: &str) -> Result<Vec<CardRow>> {
    goods::taxes(c)?;
    let tx = c.unchecked_transaction()?;
    let id = match instead {
        "" => new_id(&tx)?,
        other => {
            let id = unhex(other)?;
            remove(&tx, &form(&tx, &input.form)?.1, &id)?;
            id
        }
    };
    write(&tx, input, &id)?;
    let mut q = tx.prepare(&format!(
        "SELECT {ENTRY_COLUMNS} FROM entry WHERE doc = ?1 ORDER BY line"
    ))?;
    let mut found = q.query([&id])?;
    let mut rows = Vec::new();
    while let Some(r) = found.next()? {
        rows.push(entry_row(&tx, r)?);
    }
    // транзакція відкочується
    Ok(rows)
}

/// Заготовка нового документа за зразком наявного (копіювання).
pub fn draft(c: &Connection, id: &str) -> Result<Input> {
    index(c)?;
    let bytes = unhex(id)?;
    let value = Value::Blob(bytes.clone());
    let mut source = None;
    for f in forms(c)? {
        let (_, t) = form(c, f.name)?;
        let found = c
            .query_row(
                &format!(
                    "SELECT {}, {} FROM t{} WHERE {} = ?1",
                    t.sql("ВидОперации"),
                    t.sql("Комментарий"),
                    t.id,
                    t.sql("ID")
                ),
                [&value],
                |r| Ok((r.get::<_, Value>(0)?, r.get::<_, Option<String>>(1)?)),
            )
            .optional()?;
        if let Some(found) = found {
            source = Some((f, found));
            break;
        }
    }
    let (form, (operation, comment)) =
        source.ok_or_else(|| Error("Такий документ копіювати не можна.".into()))?;
    let paying = match &operation {
        Value::Blob(o) => sheet::is_payout(&presentation(c, o)?),
        _ => false,
    };
    if matches!(form.scheme, Scheme::Salary | Scheme::Sheet) || paying {
        return Err(Error("Такий документ копіювати не можна.".into()));
    }
    if !matches!(form.scheme, Scheme::Money | Scheme::Manual) {
        let (_, table) = self::form(c, form.name)?;
        let goods = goods::read(c, &form, &table, &value)?;
        return Ok(Input {
            form: form.name.into(),
            source: id.into(),
            operation: match operation {
                Value::Blob(b) => hex(&b),
                _ => String::new(),
            },
            comment: comment.unwrap_or_default(),
            titles: goods::titles(c, &goods)?,
            goods: Some(goods),
            ..Input::default()
        });
    }
    let entries: Vec<Entry> = c
        .prepare(
            "SELECT line, dt, ct, amount, qty_dt, qty_ct, ifnull(note, '') FROM entry
             WHERE doc = ?1 AND active = 1 ORDER BY line",
        )?
        .query_map([&bytes], |r| {
            Ok((
                r.get(0)?,
                r.get::<_, Option<Vec<u8>>>(1)?.unwrap_or_default(),
                r.get::<_, Option<Vec<u8>>>(2)?.unwrap_or_default(),
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
            ))
        })?
        .collect::<std::result::Result<_, _>>()?;
    let mut merged: Vec<(Line, i64)> = Vec::new();
    for (line, dt, ct, amount, qty_dt, qty_ct, note) in entries {
        let mut sides = Vec::new();
        for (side, account, quantity) in [(0i64, dt, qty_dt), (1, ct, qty_ct)] {
            let blank_documents = matches!((form.money, side), (Money::Dt, 1) | (Money::Ct, 0));
            let mut dims = Vec::new();
            let found: Vec<(Vec<u8>, Value)> = c
                .prepare_cached(
                    "SELECT kind, value FROM entry_dim
                     WHERE doc = ?1 AND line = ?2 AND side = ?3 ORDER BY rowid",
                )?
                .query_map((&bytes, line, side), |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<std::result::Result<_, _>>()?;
            for (kind, value) in found {
                let empty = matches!(&value, Value::Null)
                    || matches!(&value, Value::Blob(b) if b.iter().all(|x| *x == 0))
                    || (blank_documents && values_of(c, &kind)? == Values::Documents);
                dims.push(Dim {
                    kind: hex(&kind),
                    value: if empty {
                        String::new()
                    } else {
                        key((&value).into())
                    },
                    title: if empty {
                        String::new()
                    } else {
                        shown(c, (&value).into())?
                    },
                });
            }
            sides.push(Side {
                account: hex(&account),
                dims,
                quantity: quantity
                    .filter(|q| *q != 0)
                    .map_or(String::new(), |q| scaled(q, 3).replace('\u{a0}', "")),
            });
        }
        let ct = sides.pop().unwrap_or_default();
        let dt = sides.pop().unwrap_or_default();
        let next = Line {
            dt,
            ct,
            note,
            ..Line::default()
        };
        // частини однієї оплати, розділеної по боргах, зливаються назад
        let same = |a: &Side, b: &Side| {
            a.account == b.account
                && a.quantity == b.quantity
                && a.dims.len() == b.dims.len()
                && a.dims.iter().zip(&b.dims).all(|(x, y)| x.value == y.value)
        };
        match merged.iter_mut().find(|(l, _)| {
            form.money != Money::No && same(&l.dt, &next.dt) && same(&l.ct, &next.ct)
        }) {
            Some((_, sum)) => *sum += amount,
            None => merged.push((next, amount)),
        }
    }
    let mut lines: Vec<Line> = merged
        .into_iter()
        .map(|(mut line, sum)| {
            line.amount = money(sum).replace('\u{a0}', "");
            line
        })
        .collect();
    if let (Some(book), Some(first)) = (meta::table(c, INCOME_BOOK, None)?, lines.first_mut()) {
        let article: Option<Option<Vec<u8>>> = c
            .query_row(
                &format!(
                    "SELECT {} FROM t{} WHERE {} = ?1 LIMIT 1",
                    book.sql("Статья"),
                    book.id,
                    book.sql("Recorder")
                ),
                [&bytes],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(Some(article)) = article {
            first.income = format!("b{}", hex(&article));
        }
    }
    let operation = match operation {
        Value::Blob(b) => hex(&b),
        _ => String::new(),
    };
    Ok(Input {
        form: form.name.into(),
        source: id.into(),
        operation,
        comment: comment.unwrap_or_default(),
        lines,
        ..Input::default()
    })
}

/// Заготовка порожнього документа: гроші та звичні рахунки — як в останньому такому.
pub fn blank(c: &Connection, name: &str, operation: &str) -> Result<Input> {
    index(c)?;
    let (form, table) = form(c, name)?;
    let mut input = Input {
        form: form.name.into(),
        operation: operation.into(),
        lines: vec![Line::default()],
        ..Input::default()
    };
    if form.scheme == Scheme::Manual {
        return Ok(input);
    }
    if form.scheme == Scheme::Salary {
        input.lines.clear();
        input.salary = Some(Salary::default());
        return Ok(input);
    }
    if form.scheme == Scheme::Sheet {
        input.lines.clear();
        input.sheet = Some(Sheet::default());
        return Ok(input);
    }
    let operation = match operation {
        // без вибору — найчастіша операція серед останніх документів
        "" => c
            .query_row(
                &format!(
                    "SELECT op FROM (SELECT {} AS op FROM t{} ORDER BY {} DESC LIMIT 100)
                     GROUP BY op ORDER BY count(*) DESC LIMIT 1",
                    table.sql("ВидОперации"),
                    table.id,
                    table.sql("Date_Time"),
                ),
                [],
                |r| r.get(0),
            )
            .optional()?
            .unwrap_or(Value::Null),
        o => Value::Blob(unhex(o)?),
    };
    if let Value::Blob(o) = &operation {
        if form.money == Money::Ct && sheet::is_payout(&presentation(c, o)?) {
            input.operation = hex(o);
            input.lines.clear();
            input.payout = Some(sheet::usual_payout(c, form.name)?);
            return Ok(input);
        }
    }
    if form.scheme != Scheme::Money {
        let (goods, titles) = goods::blank(c, &form, &table)?;
        input.operation = match operation {
            Value::Blob(b) => hex(&b),
            _ => String::new(),
        };
        input.lines.clear();
        input.goods = Some(goods);
        input.titles = titles;
        return Ok(input);
    }
    let last: Option<Vec<u8>> = c
        .query_row(
            &format!(
                "SELECT {id} FROM t{} WHERE (?1 IS NULL OR {} = ?1)
                 AND EXISTS (SELECT 1 FROM entry WHERE doc = {id} AND active = 1)
                 ORDER BY {} DESC LIMIT 1",
                table.id,
                table.sql("ВидОперации"),
                table.sql("Date_Time"),
                id = table.sql("ID"),
            ),
            [operation],
            |r| r.get(0),
        )
        .optional()?;
    let Some(last) = last else {
        return Ok(input);
    };
    let sample = draft(c, &hex(&last))?;
    input.operation = sample.operation;
    if let Some(mut line) = sample.lines.into_iter().next() {
        let other = match form.money {
            Money::Dt => &mut line.ct,
            _ => &mut line.dt,
        };
        other.quantity.clear();
        for dim in &mut other.dims {
            dim.value.clear();
            dim.title.clear();
        }
        line.amount.clear();
        line.note.clear();
        input.lines = vec![line];
    }
    Ok(input)
}

/// Час документа та його ідентифікатор, якщо вже записаний.
fn moment(input: &Input) -> Result<(String, Vec<u8>)> {
    check_date(&input.date).map_err(|_| Error("Вкажіть дату документа.".into()))?;
    let time = if input.time.is_empty() {
        "12:00:00"
    } else {
        &input.time
    };
    let own = if input.id.is_empty() {
        Vec::new()
    } else {
        unhex(&input.id)?
    };
    Ok((format!("{} {time}", input.date), own))
}

/// Заповнення чи перерахунок нарахування зарплати за введеним у вікні.
/// `fill` — зібрати працівників наново, інакше лише перерахувати показані рядки.
pub fn salary_count(c: &Connection, input: &Input, fill: bool) -> Result<Salary> {
    index(c)?;
    let (period, own) = moment(input)?;
    let mut data = input.salary.clone().unwrap_or_default();
    if data.month.is_empty() {
        data.month = salary::month_of(&input.date);
    }
    if fill {
        return salary::fill(c, &data, &period, &input.number, &own);
    }
    data.warnings.clear();
    salary::recalculate(c, &mut data, &period, &input.number, &own)?;
    Ok(data)
}

/// Заповнює (`fill`) або перераховує відомість на виплату; у базу нічого не пише.
pub fn sheet_count(c: &Connection, input: &Input, fill: bool) -> Result<Sheet> {
    index(c)?;
    let (period, own) = moment(input)?;
    let mut data = input.sheet.clone().unwrap_or_default();
    if data.month.is_empty() {
        data.month = salary::month_of(&input.date);
    }
    if fill {
        return sheet::fill(c, &data, &period, &own);
    }
    data.warnings.clear();
    sheet::recalculate(c, &mut data, &period, &own)?;
    Ok(data)
}

/// Відомості, за якими ще можна платити цим видом документа.
pub fn unpaid_sheets(c: &Connection, input: &Input) -> Result<Vec<Unpaid>> {
    index(c)?;
    let own = match input.id.as_str() {
        "" => Vec::new(),
        id => unhex(id)?,
    };
    sheet::unpaid(c, &input.form, &own)
}
