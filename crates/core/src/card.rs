//! Картка рахунку та журнал проводок.
use crate::{check_date, date_ua, hex, money, presentation, scaled, shown, unhex, unkey, PAGE};
use oblik_storage::rusqlite::{params_from_iter, types::Value, Connection, OptionalExtension, Row};
use oblik_storage::{Error, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize)]
pub struct CardRow {
    /// Ідентифікатор документа-реєстратора.
    pub id: Option<String>,
    pub period: String,
    pub document: String,
    pub debit_account: String,
    pub debit_analytics: String,
    pub debit_quantity: String,
    pub credit_account: String,
    pub credit_analytics: String,
    pub credit_quantity: String,
    pub amount: String,
    pub note: String,
    /// Куди ведуть рахунки та кожне значення аналітики.
    pub debit_account_link: Option<String>,
    pub credit_account_link: Option<String>,
    pub debit_links: Vec<Link>,
    pub credit_links: Vec<Link>,
}

/// Текст і картка об'єкта, на яку він веде (якщо веде).
#[derive(Debug, Serialize)]
pub struct Link {
    pub text: String,
    pub id: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Card {
    pub rows: Vec<CardRow>,
    pub total: usize,
}

pub(crate) const SUBTREE: &str = "WITH RECURSIVE sub(id) AS (
    SELECT ?1 UNION SELECT a.id FROM account a JOIN sub ON a.parent = sub.id)";

/// Відбір проводок за одним значенням аналітики.
#[derive(Debug, Deserialize)]
pub struct Only {
    pub kind: String,
    pub value: String,
}

pub(crate) const ENTRY_COLUMNS: &str = "period, doc, line, dt, ct, amount, qty_dt, qty_ct, note";

pub(crate) fn entry_row(c: &Connection, r: &Row) -> Result<CardRow> {
    let doc: Option<Vec<u8>> = r.get(1)?;
    let line: i64 = r.get(2)?;
    let name = |id: Option<Vec<u8>>| match id {
        Some(id) => presentation(c, &id),
        None => Ok(String::new()),
    };
    let quantity = |q: Option<i64>| {
        q.filter(|q| *q != 0)
            .map_or(String::new(), |q| scaled(q, 3))
    };
    let period: String = r.get(0)?;
    let dt: Option<Vec<u8>> = r.get(3)?;
    let ct: Option<Vec<u8>> = r.get(4)?;
    let debit_links = analytics(c, doc.as_deref(), line, 0)?;
    let credit_links = analytics(c, doc.as_deref(), line, 1)?;
    let joined = |links: &[Link]| {
        let texts: Vec<&str> = links.iter().map(|l| l.text.as_str()).collect();
        texts.join("; ")
    };
    Ok(CardRow {
        id: doc.as_deref().map(hex),
        period: date_ua(period.get(..10).unwrap_or(&period)),
        debit_analytics: joined(&debit_links),
        credit_analytics: joined(&credit_links),
        debit_account_link: dt.as_deref().map(hex),
        credit_account_link: ct.as_deref().map(hex),
        debit_links,
        credit_links,
        document: name(doc)?,
        debit_account: name(dt)?,
        credit_account: name(ct)?,
        amount: money(r.get(5)?),
        debit_quantity: quantity(r.get(6)?),
        credit_quantity: quantity(r.get(7)?),
        note: r.get::<_, Option<String>>(8)?.unwrap_or_default(),
    })
}

pub fn account_card(
    c: &Connection,
    account: &str,
    from: &str,
    to: &str,
    only: Option<&Only>,
    page: usize,
) -> Result<Card> {
    account_card_for(c, account, from, to, only, page, "")
}

pub fn account_card_for(
    c: &Connection,
    account: &str,
    from: &str,
    to: &str,
    only: Option<&Only>,
    page: usize,
    company: &str,
) -> Result<Card> {
    crate::links::ensure(c)?;
    check_date(from)?;
    check_date(to)?;
    let mut params = vec![
        Value::Blob(unhex(account)?),
        Value::Text(from.into()),
        Value::Text(format!("{to} 23:59:59")),
    ];
    let sides = match only {
        None => "dt IN (SELECT id FROM sub) OR ct IN (SELECT id FROM sub)".to_string(),
        Some(only) => {
            params.push(Value::Blob(unhex(&only.kind)?));
            params.push(unkey(&only.value)?);
            let side = |column: &str, side: u8| {
                format!(
                    "({column} IN (SELECT id FROM sub) AND (SELECT d.value FROM entry_dim d
                      WHERE d.doc IS entry.doc AND d.line = entry.line AND d.side = {side}
                        AND d.kind = ?4) IS ?5)"
                )
            };
            format!("{} OR {}", side("dt", 0), side("ct", 1))
        }
    };
    let mut condition = format!("active = 1 AND period >= ?2 AND period <= ?3 AND ({sides})");
    if !company.is_empty() {
        condition.push_str(" AND org IS ?");
        params.push(crate::balance::scope(company)?.map_or(Value::Null, Value::Blob));
    }
    let total: i64 = c.query_row(
        &format!("{SUBTREE} SELECT count(*) FROM entry WHERE {condition}"),
        params_from_iter(&params),
        |r| r.get(0),
    )?;
    let mut q = c.prepare(&format!(
        "{SUBTREE} SELECT {ENTRY_COLUMNS} FROM entry
         WHERE {condition} ORDER BY period, doc, line LIMIT {PAGE} OFFSET {}",
        page * PAGE
    ))?;
    let mut found = q.query(params_from_iter(&params))?;
    let mut rows = Vec::new();
    while let Some(r) = found.next()? {
        rows.push(entry_row(c, r)?);
    }
    Ok(Card {
        rows,
        total: total as usize,
    })
}

#[derive(Debug, Serialize)]
pub struct Journal {
    pub rows: Vec<CardRow>,
    pub total: usize,
    /// Сума всіх відібраних проводок, а не лише показаної сторінки.
    pub sum: String,
}

/// Відбір журналу проводок. Порожнє поле нічого не обмежує.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct JournalFilter {
    /// Код рахунку дебету; субрахунки входять.
    pub debit: String,
    pub credit: String,
    /// Текст у змісті, назві документа чи аналітиці або точна сума.
    pub search: String,
    /// Вид документа: номер таблиці або `none` — проводки без документа.
    pub kind: String,
    /// Організація: її ідентифікатор (hex) або `none` — проводки без організації.
    pub org: String,
    /// Текст у аналітиці будь-якої сторони (контрагент, договір, працівник…).
    pub party: String,
    /// Межі суми проводки; порожнє поле нічого не обмежує.
    pub min: String,
    pub max: String,
    /// Підозрілі проводки: `zero`, `same` (Дт = Кт), `nodoc`, `storno`.
    pub problem: String,
    /// Колонка сортування: `period` (за замовчуванням), `amount`, `doc`, `dt`, `ct`.
    pub sort: String,
    pub desc: bool,
}

/// Що розпізнано в рядку пошуку: слова пошуку, рахунки (`дт:301`, `кт:70`) і межі суми
/// (`>500`, `<1000`, `100..500`). Те, що не вдалося розпізнати, лишається словом.
#[derive(Debug, Default)]
struct Typed {
    debit: Vec<String>,
    credit: Vec<String>,
    min: Vec<i64>,
    max: Vec<i64>,
    words: Vec<String>,
}

fn parse_search(text: &str) -> Typed {
    let amount = |t: &str| crate::input::parse_scaled(t, 2).ok();
    let mut out = Typed::default();
    for token in text.split_whitespace() {
        let lower = token.to_lowercase();
        let account = |prefixes: [&str; 3]| {
            prefixes
                .iter()
                .find_map(|p| lower.strip_prefix(p))
                .filter(|code| !code.is_empty())
                .map(str::to_string)
        };
        if let Some(code) = account(["дт:", "dt:", "dr:"]) {
            out.debit.push(code);
        } else if let Some(code) = account(["кт:", "ct:", "cr:"]) {
            out.credit.push(code);
        } else if let Some(a) = token
            .strip_prefix(">=")
            .or(token.strip_prefix('>'))
            .and_then(amount)
        {
            out.min.push(a);
        } else if let Some(a) = token
            .strip_prefix("<=")
            .or(token.strip_prefix('<'))
            .and_then(amount)
        {
            out.max.push(a);
        } else if let Some((lo, hi)) = token
            .split_once("..")
            .and_then(|(l, h)| Some((amount(l)?, amount(h)?)))
        {
            out.min.push(lo);
            out.max.push(hi);
        } else {
            out.words.push(token.to_string());
        }
    }
    out
}

/// Умова SQL та її параметри для відбору журналу.
fn journal_condition(
    c: &Connection,
    from: &str,
    to: &str,
    filter: &JournalFilter,
) -> Result<(String, Vec<Value>)> {
    crate::links::ensure(c)?;
    check_date(from)?;
    check_date(to)?;
    let mut params = vec![
        Value::Text(from.into()),
        Value::Text(format!("{to} 23:59:59")),
    ];
    let mut condition = "active = 1 AND period >= ?1 AND period <= ?2".to_string();
    let typed = parse_search(&filter.search);
    let accounts = [("dt", filter.debit.trim()), ("ct", filter.credit.trim())]
        .into_iter()
        .chain(typed.debit.iter().map(|code| ("dt", code.as_str())))
        .chain(typed.credit.iter().map(|code| ("ct", code.as_str())));
    for (column, code) in accounts {
        if code.is_empty() {
            continue;
        }
        let account: Vec<u8> = c
            .query_row("SELECT id FROM account WHERE code = ?1", [code], |r| {
                r.get(0)
            })
            .optional()?
            .ok_or_else(|| Error("Такого рахунку немає.".into()))?;
        params.push(Value::Blob(account));
        condition.push_str(&format!(
            " AND {column} IN (WITH RECURSIVE sub(id) AS (
                SELECT ?{} UNION SELECT a.id FROM account a JOIN sub ON a.parent = sub.id)
              SELECT id FROM sub)",
            params.len()
        ));
    }
    match filter.kind.trim() {
        "" => {}
        "none" => condition.push_str(" AND doc IS NULL"),
        id => {
            let id: i64 = id
                .parse()
                .map_err(|_| Error("Невідомий вид документа.".into()))?;
            params.push(Value::Integer(id));
            condition.push_str(&format!(
                " AND doc IN (SELECT id FROM object WHERE table_id = ?{})",
                params.len()
            ));
        }
    }
    match filter.org.trim() {
        "" => {}
        "none" => condition.push_str(" AND org IS NULL"),
        id => {
            params.push(Value::Blob(unhex(id)?));
            condition.push_str(&format!(" AND org = ?{}", params.len()));
        }
    }
    for (text, op) in [(filter.min.trim(), ">="), (filter.max.trim(), "<=")] {
        if text.is_empty() {
            continue;
        }
        let amount = crate::input::parse_scaled(text, 2)
            .map_err(|_| Error("Сума в відборі має бути числом.".into()))?;
        params.push(Value::Integer(amount));
        condition.push_str(&format!(" AND amount {op} ?{}", params.len()));
    }
    for (amount, op) in typed
        .min
        .iter()
        .map(|a| (a, ">="))
        .chain(typed.max.iter().map(|a| (a, "<=")))
    {
        params.push(Value::Integer(*amount));
        condition.push_str(&format!(" AND amount {op} ?{}", params.len()));
    }
    condition.push_str(match filter.problem.trim() {
        "" => "",
        "zero" => " AND amount = 0",
        "same" => " AND dt IS NOT NULL AND dt = ct",
        "nodoc" => " AND doc IS NULL",
        "storno" => " AND amount < 0",
        _ => return Err(Error("Невідомий вид перевірки.".into())),
    });
    let party = filter.party.trim();
    if !party.is_empty() {
        crate::browse::add_search(c)?;
        params.push(Value::Text(party.to_lowercase()));
        condition.push_str(&format!(
            " AND EXISTS (SELECT 1 FROM entry_dim d JOIN ref r ON r.id = d.value
                 WHERE d.doc IS entry.doc AND d.line = entry.line AND has(r.text, ?{}))",
            params.len()
        ));
    }
    // кожне слово пошуку має знайтися: у змісті, назві документа, аналітиці або як сума
    for word in &typed.words {
        crate::browse::add_search(c)?;
        params.push(Value::Text(word.to_lowercase()));
        let text = params.len();
        let mut any = format!(
            "has(note, ?{text})
             OR doc IN (SELECT id FROM ref WHERE has(text, ?{text}))
             OR EXISTS (SELECT 1 FROM entry_dim d JOIN ref r ON r.id = d.value
                 WHERE d.doc IS entry.doc AND d.line = entry.line AND has(r.text, ?{text}))"
        );
        // слово з літерами сумою не є
        if let Ok(amount) = crate::input::parse_scaled(word, 2) {
            params.push(Value::Integer(amount));
            any.push_str(&format!(" OR amount = ?{}", params.len()));
        }
        condition.push_str(&format!(" AND ({any})"));
    }
    Ok((condition, params))
}

/// Порядок рядків: за вибраною колонкою, а за рівних значень — за датою, документом і рядком.
fn order(filter: &JournalFilter) -> String {
    let column = match filter.sort.as_str() {
        "amount" => "amount",
        "doc" => "(SELECT text FROM ref WHERE id = entry.doc)",
        "dt" => "(SELECT code FROM account WHERE id = entry.dt)",
        "ct" => "(SELECT code FROM account WHERE id = entry.ct)",
        _ => "period",
    };
    let way = if filter.desc { "DESC" } else { "ASC" };
    format!("{column} {way}, period, doc, line")
}

/// Один рядок зведення журналу.
#[derive(Debug, Serialize)]
pub struct JournalGroup {
    /// Значення, яким це зведення відбирається: код рахунку, місяць, номер виду документа, ідентифікатор документа.
    pub key: String,
    pub title: String,
    pub count: usize,
    pub sum: String,
}

/// Зведення проводок за відбором (для рахунків ключ — код рахунку): `debit`, `credit` (за рахунками), `month`, `kind` (за видом
/// документа), `document`. Найбільші суми — першими; документів показується не більше 500.
pub fn journal_groups(
    c: &Connection,
    from: &str,
    to: &str,
    filter: &JournalFilter,
    by: &str,
) -> Result<Vec<JournalGroup>> {
    let (condition, params) = journal_condition(c, from, to, filter)?;
    let key = match by {
        "debit" => "ifnull((SELECT code FROM account WHERE id = entry.dt), '')",
        "credit" => "ifnull((SELECT code FROM account WHERE id = entry.ct), '')",
        "month" => "substr(period, 1, 7)",
        "kind" => "ifnull((SELECT table_id FROM object WHERE id = entry.doc), 'none')",
        "document" => "ifnull(lower(hex(doc)), 'none')",
        "org" => "ifnull(lower(hex(org)), 'none')",
        _ => return Err(Error("Невідомий вид зведення.".into())),
    };
    let limit = if by == "document" { 500 } else { 5000 };
    let mut q = c.prepare(&format!(
        "SELECT {key}, count(*), sum(amount) FROM entry WHERE {condition}
         GROUP BY 1 ORDER BY sum(amount) DESC, 1 LIMIT {limit}"
    ))?;
    let mut found = q.query(params_from_iter(&params))?;
    let mut out = Vec::new();
    while let Some(r) = found.next()? {
        let key = match r.get::<_, Value>(0)? {
            Value::Text(t) => t,
            Value::Integer(i) => i.to_string(),
            _ => String::new(),
        };
        let title = match by {
            "debit" | "credit" if key.is_empty() => String::new(),
            "debit" | "credit" => {
                let name: Option<String> = c
                    .query_row("SELECT title FROM account WHERE code = ?1", [&key], |r| {
                        r.get(0)
                    })
                    .optional()?;
                format!("{key} {}", name.unwrap_or_default())
                    .trim()
                    .to_string()
            }
            "month" => key.clone(),
            "kind" if key == "none" => String::new(),
            "kind" => c
                .query_row("SELECT title FROM src_table WHERE id = ?1", [&key], |r| {
                    r.get(0)
                })
                .optional()?
                .unwrap_or(key.clone()),
            _ if key == "none" => String::new(),
            _ => presentation(c, &unhex(&key)?)?,
        };
        out.push(JournalGroup {
            key,
            title,
            count: r.get::<_, i64>(1)? as usize,
            sum: money(r.get(2)?),
        });
    }
    Ok(out)
}

/// Кількість підозрілих проводок за період, окремо за кожною перевіркою.
pub fn journal_problems(c: &Connection, from: &str, to: &str) -> Result<Vec<(String, usize)>> {
    let mut out = Vec::new();
    for problem in ["zero", "same", "nodoc", "storno"] {
        let filter = JournalFilter {
            problem: problem.into(),
            ..JournalFilter::default()
        };
        let (condition, params) = journal_condition(c, from, to, &filter)?;
        let count: i64 = c.query_row(
            &format!("SELECT count(*) FROM entry WHERE {condition}"),
            params_from_iter(&params),
            |r| r.get(0),
        )?;
        out.push((problem.to_string(), count as usize));
    }
    Ok(out)
}

/// Усі проводки періоду в порядку дат, як у журналі проводок 1С.
pub fn journal(
    c: &Connection,
    from: &str,
    to: &str,
    filter: &JournalFilter,
    page: usize,
) -> Result<Journal> {
    let (condition, params) = journal_condition(c, from, to, filter)?;
    let (total, sum): (i64, i64) = c.query_row(
        &format!("SELECT count(*), ifnull(sum(amount), 0) FROM entry WHERE {condition}"),
        params_from_iter(&params),
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let mut q = c.prepare(&format!(
        "SELECT {ENTRY_COLUMNS} FROM entry
         WHERE {condition} ORDER BY {} LIMIT {PAGE} OFFSET {}",
        order(filter),
        page * PAGE
    ))?;
    let mut found = q.query(params_from_iter(&params))?;
    let mut rows = Vec::new();
    while let Some(r) = found.next()? {
        rows.push(entry_row(c, r)?);
    }
    Ok(Journal {
        rows,
        total: total as usize,
        sum: money(sum),
    })
}

/// Кореспонденція рахунків за відбором: сума й кількість проводок для кожної пари Дт/Кт.
#[derive(Debug, Serialize)]
pub struct Correspondence {
    pub debit: String,
    pub credit: String,
    pub count: usize,
    pub sum: String,
}

/// Пари рахунків із найбільшою сумою — першими. Рахунки як у проводках, без згортання.
pub fn journal_correspondence(
    c: &Connection,
    from: &str,
    to: &str,
    filter: &JournalFilter,
) -> Result<Vec<Correspondence>> {
    let (condition, params) = journal_condition(c, from, to, filter)?;
    let mut q = c.prepare(&format!(
        "SELECT (SELECT code FROM account WHERE id = dt), (SELECT code FROM account WHERE id = ct),
                count(*), sum(amount)
         FROM entry WHERE {condition} GROUP BY dt, ct ORDER BY sum(amount) DESC"
    ))?;
    let mut found = q.query(params_from_iter(&params))?;
    let mut out = Vec::new();
    while let Some(r) = found.next()? {
        out.push(Correspondence {
            debit: r.get::<_, Option<String>>(0)?.unwrap_or_default(),
            credit: r.get::<_, Option<String>>(1)?.unwrap_or_default(),
            count: r.get::<_, i64>(2)? as usize,
            sum: money(r.get(3)?),
        });
    }
    Ok(out)
}

/// Усі проводки відбору як таблиця CSV для Excel: роздільник «;», кодування UTF-8 із міткою.
/// Суми — без пробілів, щоб Excel читав їх числами.
pub fn journal_csv(c: &Connection, from: &str, to: &str, filter: &JournalFilter) -> Result<String> {
    fn cell(text: &str) -> String {
        let text = text.replace('\n', " ");
        // клітинка, що починається з «=», «+», «-», «@», не має виконуватись як формула
        let text = if text.starts_with(['=', '+', '-', '@']) {
            format!("'{text}")
        } else {
            text
        };
        if text.contains([';', '"']) {
            format!("\"{}\"", text.replace('"', "\"\""))
        } else {
            text
        }
    }
    let mut out = String::from("\u{feff}");
    out.push_str(
        "Дата;Документ;Дт;Аналітика Дт;Кількість Дт;Кт;Аналітика Кт;Кількість Кт;Сума;Зміст\n",
    );
    let mut page = 0;
    loop {
        let found = journal(c, from, to, filter, page)?;
        for r in &found.rows {
            let amount: String = r.amount.chars().filter(|c| !c.is_whitespace()).collect();
            let line = [
                r.period.as_str(),
                &r.document,
                &r.debit_account,
                &r.debit_analytics,
                &r.debit_quantity,
                &r.credit_account,
                &r.credit_analytics,
                &r.credit_quantity,
                &amount,
                &r.note,
            ]
            .map(cell)
            .join(";");
            out.push_str(&line);
            out.push('\n');
        }
        page += 1;
        if page * PAGE >= found.total {
            return Ok(out);
        }
    }
}

/// Субконто однієї сторони проводки (0 — дебет, 1 — кредит).
fn analytics(c: &Connection, doc: Option<&[u8]>, line: i64, side: i64) -> Result<Vec<Link>> {
    let mut q = c.prepare_cached(
        "SELECT value FROM entry_dim WHERE doc IS ?1 AND line = ?2 AND side = ?3 ORDER BY rowid",
    )?;
    let mut found = q.query((doc, line, side))?;
    let mut out = Vec::new();
    while let Some(r) = found.next()? {
        let value = r.get_ref(0)?;
        let text = shown(c, value)?;
        if !text.is_empty() {
            out.push(Link {
                text,
                id: crate::links::link(c, value)?,
            });
        }
    }
    Ok(out)
}

/// Один рядок на сторону вибраного рахунку. Внутрішнє переміщення між
/// субрахунками дає і дебет, і кредит, іноді з різною аналітикою.
#[derive(Debug, Serialize)]
pub struct Turnover {
    pub entry: CardRow,
    pub month: String,
    pub debit: bool,
    pub kopecks: String,
    pub group_id: String,
    pub group_title: String,
}

/// Залишки вибраних рахунків (разом із субрахунками, кожен один раз) до і після періоду.
#[derive(Debug, Serialize)]
pub struct AccountBalance {
    pub opening_debit: String,
    pub opening_credit: String,
    pub closing_debit: String,
    pub closing_credit: String,
}

pub fn account_balance(
    c: &Connection,
    accounts: &[String],
    from: &str,
    to: &str,
) -> Result<AccountBalance> {
    check_date(from)?;
    check_date(to)?;
    let mut roots = Vec::new();
    for account in accounts {
        roots.push(hex(&unhex(account)?));
    }
    let ids = serde_json::to_string(&roots)?;
    // Рух між вибраними субрахунками дає і плюс, і мінус, тож на залишок не впливає.
    let (opening, turnover): (i64, i64) = c.query_row(
        "WITH RECURSIVE sub(id) AS (
           SELECT id FROM account WHERE lower(hex(id)) IN (SELECT value FROM json_each(?1))
           UNION SELECT a.id FROM account a JOIN sub ON a.parent = sub.id
         ), moves AS (
           SELECT period, amount * ((dt IS NOT NULL AND dt IN (SELECT id FROM sub))
                  - (ct IS NOT NULL AND ct IN (SELECT id FROM sub))) AS signed
           FROM entry WHERE active = 1 AND period <= ?3
         )
         SELECT coalesce(sum(CASE WHEN period < ?2 THEN signed END), 0),
                coalesce(sum(CASE WHEN period >= ?2 THEN signed END), 0)
         FROM moves",
        (ids, from, format!("{to} 23:59:59")),
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let closing = opening + turnover;
    Ok(AccountBalance {
        opening_debit: money(opening.max(0)),
        opening_credit: money((-opening).max(0)),
        closing_debit: money(closing.max(0)),
        closing_credit: money((-closing).max(0)),
    })
}

pub fn account_turnovers(
    c: &Connection,
    accounts: &[String],
    from: &str,
    to: &str,
    kind: Option<&str>,
) -> Result<Vec<Turnover>> {
    check_date(from)?;
    check_date(to)?;
    // UNION виключає повтор субрахунку, вибраного також через батьківський рахунок.
    let mut roots = Vec::new();
    for account in accounts {
        roots.push(hex(&unhex(account)?));
    }
    let ids = serde_json::to_string(&roots)?;
    let dimension = kind.map(unhex).transpose()?;
    crate::links::ensure(c)?;
    // Одне читання на весь період. Сторінки картки тут не обмежують підсумки.
    let mut q = c.prepare(&format!(
        "WITH RECURSIVE sub(id) AS (
           SELECT id FROM account WHERE lower(hex(id)) IN (SELECT value FROM json_each(?1))
           UNION SELECT a.id FROM account a JOIN sub ON a.parent = sub.id
         ), sides(side) AS (VALUES(0),(1))
         SELECT {ENTRY_COLUMNS}, sides.side,
           (SELECT d.value FROM entry_dim d WHERE d.doc IS entry.doc
            AND d.line = entry.line AND d.side = sides.side AND d.kind = ?4
            ORDER BY d.rowid LIMIT 1)
         FROM entry CROSS JOIN sides
         WHERE active = 1 AND period BETWEEN ?2 AND ?3
           AND CASE sides.side WHEN 0 THEN dt ELSE ct END IN (SELECT id FROM sub)
         ORDER BY period, doc, line, sides.side"
    ))?;
    let mut found = q.query((ids, from, format!("{to} 23:59:59"), dimension))?;
    let mut result = Vec::new();
    while let Some(row) = found.next()? {
        if result.len() >= 50000 {
            return Err(Error("Звузьте період звіту.".into()));
        }
        let period: String = row.get(0)?;
        let value = row.get_ref(10)?;
        result.push(Turnover {
            entry: entry_row(c, row)?,
            month: period.chars().take(7).collect(),
            debit: row.get::<_, i64>(9)? == 0,
            kopecks: row.get::<_, i64>(5)?.to_string(),
            group_id: crate::key(value),
            group_title: shown(c, value)?,
        });
    }
    Ok(result)
}
