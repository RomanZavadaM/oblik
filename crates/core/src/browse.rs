//! Перегляд, відбір і групування будь-якого перенесеного довідника, документа чи регістру.
use crate::input::parse_scaled;
use crate::{date_ua, key, presentation, scaled, shown, unkey, PAGE};
use oblik_storage::rusqlite::{
    functions::FunctionFlags, params_from_iter, types::Value, types::ValueRef, Connection, Row,
};
use oblik_storage::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize)]
pub struct TableInfo {
    /// Внутрішня назва, наприклад `ОперацияБух`.
    pub name: String,
    pub id: i64,
    pub kind: String,
    pub title: String,
    pub rows: i64,
}

/// Колонка, за якою можна групувати.
#[derive(Debug, Serialize)]
pub struct GroupColumn {
    pub pos: i64,
    pub title: String,
}

#[derive(Debug, Serialize, Default)]
pub struct Page {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub total: usize,
    /// Куди веде кожна клітинка.
    pub links: Vec<Vec<Option<String>>>,
    /// Для кожного рядка: картка, яку він відкриває.
    pub documents: Vec<Option<String>>,
    pub groupable: Vec<GroupColumn>,
    /// Чи є колонка дати, тобто чи діє відбір за періодом.
    pub dated: bool,
    /// Номери показаних колонок: за ними задаються відбір і сортування.
    pub positions: Vec<i64>,
}

#[derive(Debug, Serialize, Default)]
pub struct Groups {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
    /// Ключ групи для переходу до її рядків.
    pub keys: Vec<String>,
    /// Картка об'єкта групи.
    pub links: Vec<Option<String>>,
    /// Скільки перших колонок не є числами.
    pub text_columns: usize,
    pub total: usize,
}

/// Відбір рядків таблиці.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Filter {
    pub search: String,
    pub from: String,
    pub to: String,
    /// Лише рядки однієї групи: (колонка, ключ).
    pub group: Option<(i64, String)>,
    /// Лише колонки журналу документів замість усіх.
    pub journal: bool,
    /// Відбір по окремих колонках: (колонка, введений текст).
    pub columns: Vec<(i64, String)>,
    /// Сортування: (колонка, за спаданням).
    pub sort: Option<(i64, bool)>,
}

/// Реквізити, що показуються в журналі документів, у такому порядку.
const JOURNAL: [&str; 20] = [
    "Date_Time",
    "Number",
    "ВидОперации",
    "Контрагент",
    "ФизЛицо",
    "Сотрудник",
    "ДоговорКонтрагента",
    "Склад",
    "СкладОтправитель",
    "СкладПолучатель",
    "СчетОрганизации",
    "СчетКасса",
    "СуммаДокумента",
    "СуммаОперации",
    "Posted",
    "Выдать",
    "ПринятоОт",
    "НазначениеПлатежа",
    "Содержание",
    "Комментарий",
];

pub fn tables(c: &Connection) -> Result<Vec<TableInfo>> {
    let mut q = c.prepare("SELECT id, kind, title, rows, name FROM src_table")?;
    let mut out: Vec<TableInfo> = q
        .query_map([], |r| {
            Ok(TableInfo {
                id: r.get(0)?,
                kind: r.get(1)?,
                title: r.get(2)?,
                rows: r.get(3)?,
                name: r.get(4)?,
            })
        })?
        .collect::<std::result::Result<_, _>>()?;
    out.sort_by_cached_key(|t| (t.kind.to_lowercase(), t.title.to_lowercase()));
    Ok(out)
}

/// Скільки документів кожного виду від дати `from` (для лічильників робочого періоду).
pub fn document_counts(c: &Connection, from: &str) -> Result<Vec<(i64, i64)>> {
    let mut out = Vec::new();
    for info in tables(c)?.into_iter().filter(|t| t.kind == "Документ") {
        let t = load(c, info.id)?;
        let Some(date) = t.date() else {
            continue;
        };
        crate::check_date(from)?;
        let count = c.query_row(
            &format!("SELECT count(*) FROM t{} WHERE {} >= ?1", t.id, date.sql),
            [from],
            |r| r.get(0),
        )?;
        out.push((t.id, count));
    }
    Ok(out)
}

struct Column {
    pos: i64,
    sql: String,
    title: String,
    kind: String,
    scale: u32,
    field: String,
    name: String,
}

/// Пошук без урахування регістру, зокрема для кирилиці.
pub(crate) fn add_search(c: &Connection) -> Result<()> {
    c.create_scalar_function(
        "has",
        2,
        FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC,
        |ctx| {
            let needle: String = ctx.get(1)?;
            Ok(match ctx.get_raw(0) {
                ValueRef::Text(t) => String::from_utf8_lossy(t).to_lowercase().contains(&needle),
                _ => false,
            })
        },
    )?;
    Ok(())
}

/// Порядок літер для сортування тексту (українська абетка; російські літери — поруч).
const ALPHABET: &str = "абвгґдеёєжзиіїйклмнопрстуфхцчшщъыьэюя";

fn letters(text: &str) -> impl Iterator<Item = u32> + '_ {
    text.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match ALPHABET.chars().position(|a| a == c) {
            Some(at) => 'а' as u32 + at as u32,
            None => c as u32,
        })
}

fn add_order(c: &Connection) -> Result<()> {
    c.create_collation("ua", |a, b| letters(a).cmp(letters(b)))?;
    Ok(())
}

/// Умова для числової колонки: `100`, `>100`, `<=200`, `100..200`.
fn number(col: &Column, text: &str, params: &mut Vec<Value>) -> Result<String> {
    let mut bound = |test: &str, text: &str| -> Result<String> {
        params.push(Value::Integer(parse_scaled(text, col.scale)?));
        Ok(format!("{} {test} ?{}", col.sql, params.len()))
    };
    if let Some((low, high)) = text.split_once("..") {
        return Ok(format!("{} AND {}", bound(">=", low)?, bound("<=", high)?));
    }
    for test in [">=", "<=", ">", "<", "="] {
        if let Some(rest) = text.strip_prefix(test) {
            return bound(test, rest);
        }
    }
    bound("=", text)
}

/// Умова відбору по одній колонці: порівнюється те, що бачить користувач.
fn column_condition(col: &Column, text: &str, params: &mut Vec<Value>) -> Result<String> {
    if col.kind == "num" {
        return number(col, text, params);
    }
    params.push(Value::Text(text.to_lowercase()));
    let p = params.len();
    let n = &col.sql;
    let refs = format!("{n} IN (SELECT id FROM ref WHERE has(text, ?{p}))");
    let yes_no = format!("has(CASE {n} WHEN 0 THEN 'ні' ELSE 'так' END, ?{p}) AND {n} IS NOT NULL");
    Ok(match col.kind.as_str() {
        "ref" => refs,
        "bool" => yes_no,
        "any" => format!("(has({n}, ?{p}) OR {refs})"),
        // дата зберігається як рррр-мм-дд, а шукають дд.мм.рррр
        "date" => format!(
            "has(substr({n},9,2)||'.'||substr({n},6,2)||'.'||substr({n},1,4)||substr({n},11), ?{p})"
        ),
        _ => format!("has({n}, ?{p})"),
    })
}

fn order_expression(col: &Column) -> String {
    let n = &col.sql;
    match col.kind.as_str() {
        "ref" => format!("(SELECT text FROM ref WHERE id = {n}) COLLATE ua"),
        "any" => format!("coalesce((SELECT text FROM ref WHERE id = {n}), {n}) COLLATE ua"),
        "str" => format!("{n} COLLATE ua"),
        _ => n.clone(),
    }
}

struct Table {
    id: i64,
    sql_name: String,
    columns: Vec<Column>,
}

fn load(c: &Connection, id: i64) -> Result<Table> {
    let sql_name: String = c
        .query_row("SELECT sql_name FROM src_table WHERE id = ?1", [id], |r| {
            r.get(0)
        })
        .map_err(|_| Error("Такої таблиці немає.".into()))?;
    let mut q = c.prepare(
        "SELECT pos, title, kind, scale, field, name FROM src_column WHERE table_id = ?1 ORDER BY pos",
    )?;
    let columns = q
        .query_map([id], |r| {
            Ok(Column {
                pos: r.get(0)?,
                sql: format!("c{}", r.get::<_, i64>(0)?),
                title: r.get(1)?,
                kind: r.get(2)?,
                scale: r.get(3)?,
                field: r.get(4)?,
                name: r.get(5)?,
            })
        })?
        .collect::<std::result::Result<_, _>>()?;
    Ok(Table {
        id,
        sql_name,
        columns,
    })
}

impl Table {
    fn field(&self, name: &str) -> Option<&Column> {
        self.columns.iter().find(|c| c.field == name)
    }

    fn date(&self) -> Option<&Column> {
        self.field("Date_Time").or_else(|| self.field("Period"))
    }

    /// Службові колонки не показуються.
    fn visible(&self) -> impl Iterator<Item = &Column> {
        self.columns.iter().filter(|c| {
            !matches!(
                c.field.as_str(),
                "ID" | "NumberPrefix" | "PredefinedID" | "Fld9785"
            )
        })
    }

    /// Числа, які має сенс додавати.
    fn sums(&self) -> Vec<&Column> {
        self.visible()
            .filter(|c| c.kind == "num" && !c.field.starts_with("LineNo"))
            .collect()
    }

    /// Колонка з об'єктом, картку якого відкриває рядок.
    fn target(&self) -> Option<&Column> {
        if self.sql_name.contains('.') {
            self.field("_Owner")
        } else {
            self.field("ID").or_else(|| self.field("Recorder"))
        }
    }

    fn column(&self, pos: i64) -> Result<&Column> {
        self.columns
            .iter()
            .find(|c| c.pos == pos)
            .ok_or_else(|| Error("Такої колонки немає.".into()))
    }

    /// Умова відбору та її параметри.
    fn condition(&self, c: &Connection, filter: &Filter) -> Result<(String, Vec<Value>)> {
        let mut sql = String::from("1");
        let mut params = Vec::new();
        let needle = filter.search.trim().to_lowercase();
        add_search(c)?;
        for (pos, text) in &filter.columns {
            let text = text.trim();
            if !text.is_empty() {
                let col = self.column(*pos)?;
                let test = column_condition(col, text, &mut params)?;
                sql.push_str(&format!(" AND ({test})"));
            }
        }
        if !needle.is_empty() {
            params.push(Value::Text(needle));
            let p = params.len();
            let mut any = vec!["0".to_string()];
            for col in self.visible() {
                let n = &col.sql;
                let refs = format!("{n} IN (SELECT id FROM ref WHERE has(text, ?{p}))");
                match col.kind.as_str() {
                    "str" | "date" => any.push(format!("has({n}, ?{p})")),
                    "ref" => any.push(refs),
                    "any" => any.push(format!("has({n}, ?{p}) OR {refs}")),
                    _ => {}
                }
            }
            sql.push_str(&format!(" AND ({})", any.join(" OR ")));
        }
        if let Some(date) = self.date() {
            for (value, test) in [(&filter.from, ">= ?"), (&filter.to, "<= ?")] {
                if !value.is_empty() {
                    crate::check_date(value)?;
                    let end = if test.starts_with('<') {
                        " 23:59:59"
                    } else {
                        ""
                    };
                    params.push(Value::Text(format!("{value}{end}")));
                    sql.push_str(&format!(" AND {} {test}{}", date.sql, params.len()));
                }
            }
        }
        if let Some((pos, group)) = &filter.group {
            let col = self.column(*pos)?;
            params.push(unkey(group)?);
            sql.push_str(&format!(
                " AND {} IS ?{}",
                group_expression(col),
                params.len()
            ));
        }
        Ok((sql, params))
    }
}

/// Дати групуються по місяцях.
fn group_expression(col: &Column) -> String {
    if col.kind == "date" {
        format!("substr({}, 1, 7)", col.sql)
    } else {
        col.sql.clone()
    }
}

/// Значення колонки так, як його бачить користувач.
fn cell(c: &Connection, col: &Column, value: ValueRef) -> Result<String> {
    Ok(match (col.kind.as_str(), value) {
        (_, ValueRef::Null) => String::new(),
        ("num", ValueRef::Integer(n)) => scaled(n, col.scale),
        ("bool", ValueRef::Integer(n)) | ("any", ValueRef::Integer(n)) => {
            if n != 0 { "так" } else { "ні" }.to_string()
        }
        ("ref", ValueRef::Blob(id)) => presentation(c, id)?,
        ("date", value) => date_ua(&shown(c, value)?),
        (_, value) => shown(c, value)?,
    })
}

pub fn table_rows(c: &Connection, table: i64, filter: &Filter, page: usize) -> Result<Page> {
    crate::links::ensure(c)?;
    let t = load(c, table)?;
    let mut columns: Vec<&Column> = t.visible().collect();
    if filter.journal {
        let brief: Vec<&Column> = JOURNAL
            .iter()
            .filter_map(|n| columns.iter().find(|c| c.name == *n).copied())
            .collect();
        // таблиця без жодного з цих реквізитів показується повністю
        if !brief.is_empty() {
            columns = brief;
        }
    }
    if columns.is_empty() {
        return Ok(Page::default());
    }
    let (condition, params) = t.condition(c, filter)?;
    let total: i64 = c.query_row(
        &format!("SELECT count(*) FROM t{} WHERE {condition}", t.id),
        params_from_iter(&params),
        |r| r.get(0),
    )?;
    let mut list: Vec<&str> = columns.iter().map(|c| c.sql.as_str()).collect();
    list.push(t.target().map_or("NULL", |c| c.sql.as_str()));
    // документи й записи регістрів — спочатку найновіші
    let order = match filter.sort {
        Some((pos, down)) => {
            add_order(c)?;
            let direction = if down { "DESC" } else { "ASC" };
            format!("{} {direction}, rowid", order_expression(t.column(pos)?))
        }
        None => t
            .date()
            .map_or("rowid".to_string(), |c| format!("{} DESC, rowid", c.sql)),
    };
    let mut q = c.prepare(&format!(
        "SELECT {} FROM t{} WHERE {condition} ORDER BY {order} LIMIT {PAGE} OFFSET {}",
        list.join(","),
        t.id,
        page * PAGE
    ))?;
    let mut found = q.query(params_from_iter(&params))?;
    let mut out = Page {
        total: total as usize,
        dated: t.date().is_some(),
        ..Page::default()
    };
    while let Some(r) = found.next()? {
        let (row, links) = cells(c, &columns, r)?;
        out.rows.push(row);
        out.links.push(links);
        out.documents
            .push(crate::links::link(c, r.get_ref(columns.len())?)?);
    }
    out.columns = columns.iter().map(|c| c.title.clone()).collect();
    out.positions = columns.iter().map(|c| c.pos).collect();
    out.groupable = columns
        .iter()
        .filter(|c| c.kind != "num")
        .map(|c| GroupColumn {
            pos: c.pos,
            title: if c.kind == "date" {
                format!("{} (по місяцях)", c.title)
            } else {
                c.title.clone()
            },
        })
        .collect();
    Ok(out)
}

/// Найбільше груп, що показуються.
const GROUPS: usize = 2000;

/// Кількість рядків і суми числових колонок по кожному значенню колонки `by`.
pub fn table_groups(c: &Connection, table: i64, by: i64, filter: &Filter) -> Result<Groups> {
    crate::links::ensure(c)?;
    let t = load(c, table)?;
    let by = t
        .columns
        .iter()
        .find(|col| col.pos == by)
        .ok_or_else(|| Error("Такої колонки немає.".into()))?;
    let sums = t.sums();
    let (condition, params) = t.condition(c, filter)?;
    let group = group_expression(by);
    let mut list = vec![group.clone(), "count(*)".to_string()];
    // total() не переповнюється на сміттєвих колонках, суми грошей лишаються точними
    list.extend(sums.iter().map(|c| format!("total({})", c.sql)));
    let from = format!("FROM t{} WHERE {condition} GROUP BY {group}", t.id);
    let total: i64 = c.query_row(
        &format!("SELECT count(*) FROM (SELECT 1 {from})"),
        params_from_iter(&params),
        |r| r.get(0),
    )?;
    let mut q = c.prepare(&format!(
        "SELECT {} {from} ORDER BY 1 LIMIT {GROUPS}",
        list.join(",")
    ))?;
    let mut found = q.query(params_from_iter(&params))?;
    let mut out = Groups {
        total: total as usize,
        text_columns: 1,
        ..Groups::default()
    };
    while let Some(r) = found.next()? {
        let value = r.get_ref(0)?;
        let title = if by.kind == "date" {
            let month = shown(c, value)?;
            match month.split_once('-') {
                Some((y, m)) => format!("{m}.{y}"),
                None => month,
            }
        } else {
            cell(c, by, value)?
        };
        let mut row = vec![title, r.get::<_, i64>(1)?.to_string()];
        for (i, col) in sums.iter().enumerate() {
            let sum: f64 = r.get(i + 2)?;
            row.push(scaled(sum.round() as i64, col.scale));
        }
        out.links.push(crate::links::link(c, value)?);
        out.keys.push(key(r.get_ref(0)?));
        out.rows.push(row);
    }
    // назви посилань відомі лише тут, тому впорядкування за ними — після запиту
    let mut order: Vec<usize> = (0..out.rows.len()).collect();
    if by.kind != "date" {
        order.sort_by_cached_key(|i| out.rows[*i][0].to_lowercase());
        out.rows = order.iter().map(|i| out.rows[*i].clone()).collect();
        out.keys = order.iter().map(|i| out.keys[*i].clone()).collect();
        out.links = order.iter().map(|i| out.links[*i].clone()).collect();
    }
    out.columns = vec![by.title.clone(), "Рядків".to_string()];
    out.columns.extend(sums.iter().map(|c| c.title.clone()));
    Ok(out)
}

/// Тексти клітинок рядка та куди вони ведуть.
fn cells(
    c: &Connection,
    columns: &[&Column],
    r: &Row,
) -> Result<(Vec<String>, Vec<Option<String>>)> {
    let mut row = Vec::with_capacity(columns.len());
    let mut links = Vec::with_capacity(columns.len());
    for (i, col) in columns.iter().enumerate() {
        row.push(cell(c, col, r.get_ref(i)?)?);
        links.push(crate::links::link(c, r.get_ref(i)?)?);
    }
    Ok((row, links))
}

/// Рядки з посиланнями під спільними заголовками.
#[derive(Default)]
pub(crate) struct Matched {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub links: Vec<Vec<Option<String>>>,
}

/// Заголовки та рядки, де колонка `pos` дорівнює `value`; без колонки `skip`.
pub(crate) fn matching(
    c: &Connection,
    table: i64,
    pos: i64,
    value: &Value,
    skip: &str,
) -> Result<Matched> {
    let t = load(c, table)?;
    let columns: Vec<&Column> = t.visible().filter(|c| c.field != skip).collect();
    if columns.is_empty() {
        return Ok(Matched::default());
    }
    let list: Vec<&str> = columns.iter().map(|c| c.sql.as_str()).collect();
    let mut q = c.prepare(&format!(
        "SELECT {} FROM t{table} WHERE c{pos} = ?1 ORDER BY rowid LIMIT 5000",
        list.join(",")
    ))?;
    let mut found = q.query([value])?;
    let mut rows = Vec::new();
    while let Some(r) = found.next()? {
        rows.push(cells(c, &columns, r)?);
    }
    // порядок рядків табличної частини задає номер рядка
    if let Some(line) = columns.iter().position(|c| c.field.starts_with("LineNo")) {
        rows.sort_by_key(|(r, _)| r[line].replace('\u{a0}', "").parse::<i64>().unwrap_or(0));
    }
    let (rows, links) = rows.into_iter().unzip();
    Ok(Matched {
        columns: columns.iter().map(|c| c.title.clone()).collect(),
        rows,
        links,
    })
}

/// Залишки регістру накопичення або останні записи регістру відомостей на дату.
#[derive(Debug, Serialize, Default)]
pub struct Slice {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
    /// `balance` або `last`.
    pub mode: String,
}

/// Найбільше груп у зрізі.
const SLICE: usize = 5000;

fn roles(c: &Connection, table: i64) -> Result<HashMap<i64, String>> {
    let found = c
        .prepare("SELECT pos, role FROM src_role WHERE table_id = ?1")?
        .query_map([table], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<std::result::Result<_, _>>()?;
    Ok(found)
}

fn members<'a>(t: &'a Table, roles: &HashMap<i64, String>, role: &str) -> Vec<&'a Column> {
    let mut found = Vec::new();
    for col in &t.columns {
        if roles.get(&col.pos).is_some_and(|r| r == role) {
            found.push(col);
        }
    }
    found
}

fn sql_list(columns: &[&Column]) -> String {
    let names: Vec<&str> = columns.iter().map(|c| c.sql.as_str()).collect();
    names.join(",")
}

fn sort_key(row: &[String], at: &[usize]) -> String {
    let mut key = String::new();
    for i in at {
        key.push_str(&row[*i].to_lowercase());
        key.push(' ');
    }
    key
}

/// Залишок (прихід мінус витрата) за вимірами на кінець дня `date` для регістру
/// накопичення; для регістру відомостей — останній запис кожного набору вимірів.
/// Склад вимірів і ресурсів береться з конфігурації 1С, збереженої під час імпорту.
pub fn register_slice(c: &Connection, table: i64, date: &str) -> Result<Slice> {
    crate::check_date(date)?;
    crate::links::ensure(c)?;
    let t = load(c, table)?;
    let kind: String = c.query_row(
        "SELECT kind FROM src_table WHERE id = ?1",
        [table],
        |r| r.get(0),
    )?;
    let accumulation = match kind.as_str() {
        "Регістр накопичення" => true,
        "Регістр відомостей" => false,
        _ => return Err(Error("Це не регістр накопичення чи відомостей.".into())),
    };
    let roles = roles(c, table)?;
    let dims = members(&t, &roles, "dimension");
    if dims.is_empty() {
        return Err(Error("Складу вимірів немає: імпортуйте базу знову.".into()));
    }
    let Some(period) = t.date() else {
        return Err(Error("У цього регістру немає періоду.".into()));
    };
    let mut cond = format!("{} <= ?1", period.sql);
    if let Some(active) = t.field("Active") {
        cond.push_str(&format!(" AND {}=1", active.sql));
    }
    let end = format!("{date} 23:59:59");
    let group = sql_list(&dims);
    let mut out = Slice::default();
    if accumulation {
        let Some(record) = t.field("RecordKind") else {
            return Err(Error("Залишки є лише в регістрів із видом руху.".into()));
        };
        let mut resources = members(&t, &roles, "resource");
        resources.retain(|c| c.kind == "num");
        if resources.is_empty() {
            return Err(Error("Складу вимірів немає: імпортуйте базу знову.".into()));
        }
        let mut sums = Vec::new();
        for col in &resources {
            let (kind, n) = (&record.sql, &col.sql);
            sums.push(format!("total(CASE WHEN {kind}=1 THEN -{n} ELSE {n} END)"));
        }
        let sql = format!(
            "SELECT {group}, count(*), {} FROM t{} WHERE {cond} GROUP BY {group} LIMIT {}",
            sums.join(","),
            t.id,
            SLICE + 1
        );
        let mut q = c.prepare(&sql)?;
        let mut found = q.query([end.as_str()])?;
        while let Some(r) = found.next()? {
            let mut row = Vec::new();
            for (i, col) in dims.iter().enumerate() {
                row.push(cell(c, col, r.get_ref(i)?)?);
            }
            row.push(r.get::<_, i64>(dims.len())?.to_string());
            let mut zero = true;
            for (i, col) in resources.iter().enumerate() {
                let sum: f64 = r.get(dims.len() + 1 + i)?;
                let amount = sum.round() as i64;
                zero &= amount == 0;
                row.push(scaled(amount, col.scale));
            }
            if !zero {
                out.rows.push(row);
            }
        }
        out.columns = dims.iter().map(|c| c.title.clone()).collect();
        out.columns.push("Рядків".to_string());
        out.columns.extend(resources.iter().map(|c| c.title.clone()));
        let at: Vec<usize> = (0..dims.len()).collect();
        out.rows.sort_by_cached_key(|r| sort_key(r, &at));
        out.mode = "balance".to_string();
    } else {
        let mut shown: Vec<&Column> = Vec::new();
        for col in t.visible() {
            if roles.contains_key(&col.pos) || col.pos == period.pos {
                shown.push(col);
            }
        }
        let list = sql_list(&shown);
        let sql = format!(
            "SELECT {list} FROM (SELECT {list}, row_number() OVER (PARTITION BY {group}
             ORDER BY {} DESC, rowid DESC) AS n FROM t{} WHERE {cond}) WHERE n = 1 LIMIT {}",
            period.sql,
            t.id,
            SLICE + 1
        );
        let mut q = c.prepare(&sql)?;
        let mut found = q.query([end.as_str()])?;
        while let Some(r) = found.next()? {
            let mut row = Vec::new();
            for (i, col) in shown.iter().enumerate() {
                row.push(cell(c, col, r.get_ref(i)?)?);
            }
            out.rows.push(row);
        }
        out.columns = shown.iter().map(|c| c.title.clone()).collect();
        let mut at = Vec::new();
        for d in &dims {
            at.extend(shown.iter().position(|c| c.pos == d.pos));
        }
        out.rows.sort_by_cached_key(|r| sort_key(r, &at));
        out.mode = "last".to_string();
    }
    if out.rows.len() > SLICE {
        return Err(Error("Забагато груп для показу.".into()));
    }
    Ok(out)
}
