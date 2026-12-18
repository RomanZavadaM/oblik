//! Перенесення вивантаження `.dt` у нову базу oblik.
use crate::cd;
use crate::config::{split_number, Metadata};
use crate::events::{broken, Event, Events, Item, Node};
use crate::rows::{self, Cell, Column, Kind};
use crate::schema;
use oblik_storage::rusqlite::{params_from_iter, types::Value as Sql, Connection, Transaction};
use oblik_storage::{Error, Result};
use std::collections::HashMap;
use std::io::{BufRead, Read};
use std::path::Path;

#[derive(Debug, Clone)]
pub struct Progress {
    pub stage: String,
    pub done: usize,
    pub total: usize,
    pub rows: u64,
}

#[derive(Debug, Default, Clone)]
pub struct Summary {
    pub tables: usize,
    pub rows: u64,
    pub accounts: u64,
    pub entries: u64,
    /// Таблиці, свідомо не перенесені: користувачі, паролі, сертифікати.
    pub excluded: usize,
}

/// Створює базу `target` з даними вивантаження. За помилки файл бази не лишається.
pub fn import(source: &Path, target: &Path, progress: &mut dyn FnMut(Progress)) -> Result<Summary> {
    if target.exists() {
        return Err(Error("Файл бази вже існує. Виберіть іншу назву.".into()));
    }
    let source = Source::open(source)?;
    let mut part = target.as_os_str().to_owned();
    part.push(".part");
    let part = std::path::PathBuf::from(part);
    // залишок перерваного попереднього імпорту
    let _ = std::fs::remove_file(&part);
    oblik_storage::create(&part)?;
    let done = source.fill(&part, progress);
    match done {
        Ok(summary) => {
            std::fs::rename(&part, target)?;
            Ok(summary)
        }
        Err(e) => {
            let _ = std::fs::remove_file(&part);
            Err(e)
        }
    }
}

/// Звідки беруться дані.
enum Source {
    Dump(Box<dyn BufRead>),
    File(cd::Database, cd::Revision),
}

impl Source {
    /// Вид файла визначається за вмістом, а не за назвою.
    fn open(path: &Path) -> Result<Source> {
        let mut head = [0; 8];
        std::fs::File::open(path)?.read_exact(&mut head)?;
        Ok(if &head == cd::SIGNATURE {
            let (db, revision) = cd::Database::open_snapshot(path)?;
            Source::File(db, revision)
        } else {
            Source::Dump(Box::new(crate::open(path)?))
        })
    }

    fn fill(self, base: &Path, progress: &mut dyn FnMut(Progress)) -> Result<Summary> {
        match self {
            Source::Dump(input) => fill(Events::new(input), base, progress),
            Source::File(db, revision) => fill_file(db, revision, base, progress),
        }
    }
}

fn temporary(base: &Path) -> Result<Connection> {
    let c = oblik_storage::open(base)?;
    // база ще тимчасова: за збою її просто видаляють
    c.pragma_update(None, "synchronous", "OFF")?;
    c.pragma_update(None, "journal_mode", "MEMORY")?;
    c.pragma_update(None, "cache_size", -200_000)?;
    Ok(c)
}

fn fill<R: BufRead>(
    mut events: Events<R>,
    base: &Path,
    progress: &mut dyn FnMut(Progress),
) -> Result<Summary> {
    let mut c = temporary(base)?;

    let mut files: HashMap<String, Vec<u8>> = HashMap::new();
    let mut db_names = Vec::new();
    let mut depth = 0usize;
    progress(Progress {
        stage: "Читання конфігурації".into(),
        done: 0,
        total: 0,
        rows: 0,
    });
    let tables = loop {
        match events
            .next()?
            .ok_or_else(|| broken("немає розділу даних"))?
        {
            Event::Open if depth == 2 => {
                let record = events.rest()?;
                if is_schema(&record) {
                    break schema::tables(&record)?;
                }
                keep_file(&record, &mut files, &mut db_names);
            }
            Event::Open => depth += 1,
            Event::Close => depth = depth.saturating_sub(1),
            Event::Item(_) => {}
        }
    };
    let meta = Metadata::new(&files, &db_names);
    crate::doc_kind::store_specs(&c, &files, &db_names, &meta)?;
    drop(files);

    let mut summary = Summary::default();
    let tx = c.transaction()?;
    {
        let mut loader = Loader {
            c: &tx,
            meta: &meta,
            summary: &mut summary,
        };
        let total = tables.len();
        // далі йдуть дані: по одному списку на таблицю в порядку опису
        let mut next = 0;
        while next < total {
            match events.next()?.ok_or_else(|| broken("дані обірвані"))? {
                Event::Open => {
                    let table = &tables[next];
                    next += 1;
                    let columns = rows::columns(table);
                    let mut plan = loader.plan(&table.name, columns, next)?;
                    let mut count = 0u64;
                    loop {
                        match events.next()?.ok_or_else(|| broken("дані обірвані"))? {
                            Event::Open => {
                                let row = events.rest()?;
                                if let Some(plan) = &mut plan {
                                    let cells = rows::decode(&plan.columns, &row)?;
                                    loader.row(plan, &cells).map_err(|e| {
                                        Error(format!(
                                            "{} (таблиця {}, рядок {})",
                                            e,
                                            table.name,
                                            count + 1
                                        ))
                                    })?;
                                    count += 1;
                                    if count.is_multiple_of(50_000) {
                                        progress(Progress {
                                            stage: plan.title.clone(),
                                            done: next,
                                            total,
                                            rows: loader.summary.rows + count,
                                        });
                                    }
                                }
                            }
                            Event::Item(_) => {}
                            Event::Close => break,
                        }
                    }
                    if let Some(plan) = plan {
                        loader.finish(&plan, count)?;
                    }
                    if next % 50 == 0 || next == total {
                        progress(Progress {
                            stage: "Перенесення таблиць".into(),
                            done: next,
                            total,
                            rows: loader.summary.rows,
                        });
                    }
                }
                Event::Close => {}
                Event::Item(_) => {}
            }
        }
    }
    finish_base(tx, summary, tables.len(), progress)
}

fn finish_base(
    tx: Transaction,
    summary: Summary,
    tables: usize,
    progress: &mut dyn FnMut(Progress),
) -> Result<Summary> {
    progress(Progress {
        stage: "Індекси".into(),
        done: tables,
        total: tables,
        rows: summary.rows,
    });
    tx.execute_batch(
        "CREATE INDEX entry_dt ON entry (dt, period);
         CREATE INDEX entry_ct ON entry (ct, period);
         CREATE INDEX entry_period ON entry (period, doc, line);
         CREATE INDEX entry_dim_line ON entry_dim (doc, line);",
    )?;
    tx.execute(
        "INSERT INTO settings (key, value) VALUES ('import.rows', ?1)",
        [summary.rows.to_string()],
    )?;
    tx.commit()?;
    if summary.rows == 0 {
        return Err(Error("У вивантаженні не знайдено даних.".into()));
    }
    Ok(summary)
}

/// Рядки таблиці `Config` чи `Params`: назва файла та його частини по порядку.
fn stored_files(
    db: &mut cd::Database,
    table: &cd::Table,
    wanted: &dyn Fn(&str) -> bool,
) -> Result<HashMap<String, Vec<u8>>> {
    let (Some(name), Some(data)) = (table.field("FILENAME"), table.field("BINARYDATA")) else {
        return Err(Error("Незнайома будова сховища конфігурації.".into()));
    };
    let part = table.field("PARTNO");
    let name_column = cd::Column::plain(name);
    let part_column = part.map(cd::Column::plain);
    let mut parts: HashMap<String, Vec<(i64, Vec<u8>)>> = HashMap::new();
    db.records(table, &mut |db, record, blob| {
        let Cell::Text(file) = cd::cell(db, table, &name_column, record, blob)? else {
            return Ok(());
        };
        if !wanted(&file) {
            return Ok(());
        }
        let number = match &part_column {
            Some(c) => match cd::cell(db, table, c, record, blob)? {
                Cell::Num(n) => n,
                _ => 0,
            },
            None => 0,
        };
        let bytes = match cd::raw(&table.fields[data], record) {
            Some(at) => db.blob(blob, at)?,
            None => Vec::new(),
        };
        parts.entry(file).or_default().push((number, bytes));
        Ok(())
    })?;
    Ok(parts
        .into_iter()
        .map(|(file, mut list)| {
            list.sort_by_key(|p| p.0);
            let packed: Vec<u8> = list.into_iter().flat_map(|p| p.1).collect();
            (file, unpack(packed))
        })
        .collect())
}

fn fill_file(
    mut db: cd::Database,
    revision: cd::Revision,
    base: &Path,
    progress: &mut dyn FnMut(Progress),
) -> Result<Summary> {
    let mut c = temporary(base)?;
    progress(Progress {
        stage: "Читання конфігурації".into(),
        done: 0,
        total: 0,
        rows: 0,
    });
    let all = db.tables()?;
    let find = |name: &str| {
        all.iter()
            .find(|t| t.name == name)
            .ok_or_else(|| Error(format!("У базі немає таблиці {name}.")))
    };
    let files = stored_files(&mut db, find("CONFIG")?, &object_file)?;
    let params = stored_files(&mut db, find("PARAMS")?, &|n| n == "DBNames")?;
    let names = params.get("DBNames").map_or(&[][..], Vec::as_slice);
    let meta = Metadata::new(&files, names);
    crate::doc_kind::store_specs(&c, &files, names, &meta)?;
    drop(files);

    // переліки й довідники — першими, щоб назви були вже під час перенесення
    let data: Vec<(String, &cd::Table)> = all
        .iter()
        .filter_map(|t| Some((cd::logical_table(&t.name)?, t)))
        .collect();
    let total = data.len();
    let mut summary = Summary::default();
    let tx = c.transaction()?;
    {
        let mut loader = Loader {
            c: &tx,
            meta: &meta,
            summary: &mut summary,
        };
        for (number, (name, table)) in data.iter().enumerate() {
            let source = cd::columns(table);
            let columns = source
                .iter()
                .map(|c| rows::Column::new(&c.name, c.kind, c.scale))
                .collect();
            if let Some(mut plan) = loader.plan(name, columns, number + 1)? {
                let mut count = 0u64;
                let mut failed = None;
                db.records(table, &mut |db, record, blob| {
                    if failed.is_some() {
                        return Ok(());
                    }
                    let cells = source
                        .iter()
                        .map(|c| cd::cell(db, table, c, record, blob))
                        .collect::<std::io::Result<Vec<_>>>()?;
                    if let Err(e) = loader.row(&mut plan, &cells) {
                        failed = Some(Error(format!("{e} (таблиця {name})")));
                    }
                    count += 1;
                    if count.is_multiple_of(50_000) {
                        progress(Progress {
                            stage: plan.title.clone(),
                            done: number + 1,
                            total,
                            rows: loader.summary.rows + count,
                        });
                    }
                    Ok(())
                })?;
                if let Some(e) = failed {
                    return Err(e);
                }
                loader.finish(&plan, count)?;
            }
            if (number + 1) % 50 == 0 || number + 1 == total {
                progress(Progress {
                    stage: "Перенесення таблиць".into(),
                    done: number + 1,
                    total,
                    rows: loader.summary.rows,
                });
            }
        }
    }
    // На Unix інші програми можуть ігнорувати блокування файла.
    // Якщо за час читання байти змінилися, не публікуємо змішаний знімок.
    if db.revision()? != revision {
        return Err(broken("База змінилася. Повторно відкрийте її.").into());
    }
    revision.save(&tx)?;
    finish_base(tx, summary, total, progress)
}

/// Опис об'єкта конфігурації має назву-uuid.
fn object_file(name: &str) -> bool {
    name.len() == 36 && name.bytes().all(|b| b == b'-' || b.is_ascii_hexdigit())
}

fn unpack(packed: Vec<u8>) -> Vec<u8> {
    let mut data = Vec::new();
    let unpacked = flate2::read::DeflateDecoder::new(packed.as_slice())
        .take(64 << 20)
        .read_to_end(&mut data);
    if unpacked.is_err() {
        data = packed;
    }
    data
}

fn is_schema(record: &[Node]) -> bool {
    let list = record.get(1).map(Node::list).unwrap_or_default();
    matches!(record.first(), Some(Node::Item(Item::Int(_))))
        && list
            .get(1)
            .map(Node::list)
            .and_then(<[Node]>::first)
            .is_some_and(|n| matches!(n, Node::Item(Item::Bytes(_))))
}

/// Запис сховища файлів: `[_, ім'я, …, _, шматки]`. Потрібні лише описи об'єктів і `DBNames`.
fn keep_file(record: &[Node], files: &mut HashMap<String, Vec<u8>>, db_names: &mut Vec<u8>) {
    let (Some(Node::Item(Item::Bytes(name))), Some(chunks)) = (record.get(1), record.get(11))
    else {
        return;
    };
    let name = String::from_utf8_lossy(name);
    let object = object_file(&name);
    if !object && name != "DBNames" {
        return;
    }
    let packed: Vec<u8> = chunks
        .list()
        .iter()
        .filter_map(|n| match n.item() {
            Some(Item::Bytes(b)) => Some(b.as_slice()),
            _ => None,
        })
        .flatten()
        .copied()
        .collect();
    let data = unpack(packed);
    if object {
        files.entry(name.into_owned()).or_default().extend(data);
    } else {
        db_names.extend(data);
    }
}

const HIDDEN_TABLES: [&str; 6] = [
    "парол",
    "password",
    "пользовател",
    "сертификат",
    "секрет",
    "хранилищедан",
];
const HIDDEN_FIELDS: [&str; 4] = ["парол", "password", "секрет", "токен"];

fn hidden(name: &str, list: &[&str]) -> bool {
    let name = name.to_lowercase();
    list.iter().any(|h| name.contains(h))
}

fn kind_title(prefix: &str) -> Option<&'static str> {
    Some(match prefix {
        "Document" => "Документ",
        "Reference" => "Довідник",
        "AccRg" => "Регістр бухгалтерії",
        "AccRgED" => "Субконто проводок",
        "AccumRg" => "Регістр накопичення",
        "InfoRg" => "Регістр відомостей",
        "Const" => "Константа",
        "Chrc" => "План видів характеристик",
        "Acc" => "План рахунків",
        "CRg" => "Регістр розрахунку",
        "CKinds" => "План видів розрахунку",
        "Node" => "План обміну",
        "DocumentJournal" => "Журнал документів",
        "Enum" => "Перелік",
        _ => return None,
    })
}

fn standard_title(field: &str) -> Option<&'static str> {
    Some(match field {
        "ID" => "Посилання",
        "Marked" => "Позначка вилучення",
        "Date_Time" => "Дата",
        "Number" => "Номер",
        "NumberPrefix" => "Період номера",
        "Posted" => "Проведено",
        "Code" => "Код",
        "Description" => "Найменування",
        "ParentID" => "Група / батько",
        "OwnerID" => "Власник",
        "Folder" => "Не група",
        "Period" => "Період",
        "Recorder" => "Реєстратор",
        "LineNo" => "Рядок",
        "Active" => "Активність",
        "AccountDt" => "Рахунок Дт",
        "AccountCt" => "Рахунок Кт",
        "Kind" => "Вид",
        "Value" => "Значення",
        "Correspond" => "Сторона",
        "OffBalance" => "Позабалансовий",
        "_Owner" => "Власник рядка",
        "RecordKind" => "Вид руху",
        _ => return None,
    })
}

/// (назва в 1С, заголовок) колонки.
fn field_names(meta: &Metadata, field: &str) -> (String, String) {
    let (base, side) = match field.strip_suffix("Dt") {
        Some(b) if b.starts_with("Fld") => (b, " Дт"),
        _ => match field.strip_suffix("Ct") {
            Some(b) if b.starts_with("Fld") => (b, " Кт"),
            _ => (field, ""),
        },
    };
    if let Some(t) = standard_title(base) {
        return (field.to_string(), t.to_string());
    }
    if split_number(base).is_some_and(|(p, _)| p == "LineNo") {
        return ("LineNo".into(), "Рядок".into());
    }
    match meta.name(base) {
        Some(n) => (
            format!("{}{}", n.name, &field[base.len()..]),
            format!("{}{side}", n.title),
        ),
        None => (field.to_string(), field.to_string()),
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Role {
    Plain,
    Account,
    Entry,
    EntryDim,
}

struct Plan {
    id: usize,
    sql_name: String,
    name: String,
    title: String,
    kind: &'static str,
    prefix: String,
    columns: Vec<Column>,
    /// Назви колонок у 1С та заголовки, у порядку `columns`.
    names: Vec<(String, String)>,
    kept: Vec<usize>,
    /// Роль колонки регістру в конфігурації, у порядку `columns`.
    kinds: Vec<Option<&'static str>>,
    role: Role,
    insert: Option<String>,
}

impl Plan {
    fn at(&self, name: &str) -> Option<usize> {
        self.names
            .iter()
            .zip(&self.columns)
            .position(|((n, _), c)| n == name || c.field == name)
    }
}

struct Loader<'a> {
    c: &'a Connection,
    meta: &'a Metadata,
    summary: &'a mut Summary,
}

fn sql(cell: &Cell) -> Sql {
    match cell {
        Cell::Empty => Sql::Null,
        Cell::Ref(u) => Sql::Blob(u.to_vec()),
        Cell::Num(n) => Sql::Integer(*n),
        Cell::Text(s) => Sql::Text(s.clone()),
        Cell::Bool(b) => Sql::Integer(i64::from(*b)),
    }
}

fn plain_text(cell: &Cell, scale: u32) -> Option<String> {
    match cell {
        Cell::Text(s) if !s.trim().is_empty() => Some(s.trim_end().to_string()),
        Cell::Num(n) => Some((n / 10i64.pow(scale)).to_string()),
        _ => None,
    }
}

impl Loader<'_> {
    /// Чи переносити таблицю і як. `None` — службова або з секретами.
    fn plan(&mut self, table: &str, columns: Vec<Column>, id: usize) -> Result<Option<Plan>> {
        let (head, sub) = match table.split_once('.') {
            Some((h, s)) => (h, Some(s)),
            None => (table, None),
        };
        let Some((prefix, _)) = split_number(head) else {
            return Ok(None);
        };
        let Some(kind) = kind_title(prefix) else {
            return Ok(None);
        };
        let head_name = self.meta.name(head);
        let mut name = head_name.map_or(head.to_string(), |n| n.name.clone());
        let mut title = head_name.map_or(head.to_string(), |n| n.title.clone());
        if let Some(sub) = sub {
            let n = self.meta.name(sub);
            let sub_title = if sub.starts_with("ExtDim") {
                "Види субконто".to_string()
            } else {
                n.map_or(sub.to_string(), |n| n.title.clone())
            };
            name = format!("{name}.{}", n.map_or(sub.to_string(), |n| n.name.clone()));
            title = format!("{title}: {sub_title}");
        }
        if hidden(&name, &HIDDEN_TABLES) {
            self.summary.excluded += 1;
            return Ok(None);
        }
        let names: Vec<_> = columns
            .iter()
            .map(|c| field_names(self.meta, &c.field))
            .collect();
        let kept = (0..columns.len())
            .filter(|i| columns[*i].kind.is_some() && !hidden(&names[*i].0, &HIDDEN_FIELDS))
            .collect();
        let registers = sub.is_none() && matches!(prefix, "AccumRg" | "InfoRg");
        let kinds = columns
            .iter()
            .map(|c| registers.then(|| self.meta.role(&c.field)).flatten())
            .collect();
        let role = match (prefix, sub) {
            ("Acc", None) => Role::Account,
            ("AccRg", None) => Role::Entry,
            ("AccRgED", None) => Role::EntryDim,
            _ => Role::Plain,
        };
        Ok(Some(Plan {
            id,
            sql_name: table.to_string(),
            name,
            title,
            kind: if sub.is_some() {
                "Таблична частина"
            } else {
                kind
            },
            prefix: if sub.is_some() {
                "VT".into()
            } else {
                prefix.into()
            },
            columns,
            names,
            kept,
            kinds,
            role,
            insert: None,
        }))
    }

    fn row(&mut self, plan: &mut Plan, cells: &[Cell]) -> Result<()> {
        // переліки потрібні лише як назви значень
        if plan.prefix == "Enum" {
            return self.presentation(plan, cells);
        }
        if plan.kept.is_empty() {
            return Ok(());
        }
        if plan.insert.is_none() {
            let list: Vec<_> = (0..plan.kept.len()).map(|i| format!("c{i}")).collect();
            self.c
                .execute_batch(&format!("CREATE TABLE t{} ({})", plan.id, list.join(",")))?;
            plan.insert = Some(format!(
                "INSERT INTO t{} VALUES ({})",
                plan.id,
                vec!["?"; list.len()].join(",")
            ));
        }
        self.c
            .prepare_cached(plan.insert.as_deref().unwrap_or_default())?
            .execute(params_from_iter(plan.kept.iter().map(|i| sql(&cells[*i]))))?;
        self.presentation(plan, cells)?;
        match plan.role {
            Role::Plain => {}
            Role::Account => self.account(plan, cells)?,
            Role::Entry => self.entry(plan, cells)?,
            Role::EntryDim => self.entry_dim(plan, cells)?,
        }
        Ok(())
    }

    /// Подання посилання, щоб замість ідентифікаторів бачити назви.
    fn presentation(&self, plan: &Plan, cells: &[Cell]) -> Result<()> {
        let referable = matches!(
            plan.prefix.as_str(),
            "Reference" | "Document" | "Acc" | "Chrc" | "CKinds" | "Node" | "Enum"
        );
        let Some(Cell::Ref(id)) = plan.at("ID").map(|i| &cells[i]) else {
            return Ok(());
        };
        if !referable {
            return Ok(());
        }
        let text = |name: &str| {
            plan.at(name)
                .and_then(|i| plain_text(&cells[i], plan.columns[i].scale))
        };
        let shown = match plan.prefix.as_str() {
            "Document" => {
                let date = plan
                    .at("Date_Time")
                    .and_then(|i| match &cells[i] {
                        Cell::Text(d) => {
                            Some(format!(" від {}.{}.{}", &d[8..10], &d[5..7], &d[0..4]))
                        }
                        _ => None,
                    })
                    .unwrap_or_default();
                Some(format!(
                    "{} №{}{date}",
                    plan.title,
                    text("Number").unwrap_or_default()
                ))
            }
            "Enum" => match plan.at("EnumOrder").map(|i| &cells[i]) {
                Some(Cell::Num(n)) => self
                    .meta
                    .enum_values(&plan.sql_name)
                    .get(*n as usize)
                    .map(|v| v.title.clone()),
                _ => None,
            },
            "Acc" => text("Code"),
            _ => text("Description").or_else(|| text("Code")),
        };
        if let Some(shown) = shown {
            self.c
                .prepare_cached("INSERT OR REPLACE INTO ref VALUES (?1, ?2)")?
                .execute((&id[..], shown))?;
        }
        Ok(())
    }

    fn account(&mut self, plan: &Plan, cells: &[Cell]) -> Result<()> {
        let get = |name: &str| plan.at(name).map_or(Sql::Null, |i| sql(&cells[i]));
        let text = |name: &str| {
            plan.at(name)
                .and_then(|i| plain_text(&cells[i], 0))
                .unwrap_or_default()
        };
        self.c
            .prepare_cached("INSERT INTO account VALUES (?1, ?2, ?3, ?4, ?5, ?6)")?
            .execute((
                get("ID"),
                text("Code"),
                text("Description"),
                get("ParentID"),
                text("OrderField"),
                matches!(
                    plan.at("OffBalance").map(|i| &cells[i]),
                    Some(Cell::Bool(true))
                ),
            ))?;
        self.summary.accounts += 1;
        Ok(())
    }

    fn entry(&mut self, plan: &Plan, cells: &[Cell]) -> Result<()> {
        for needed in ["Period", "AccountDt", "AccountCt", "Сумма"] {
            if plan.at(needed).is_none() {
                return Err(Error(format!(
                    "У регістрі бухгалтерії немає поля «{needed}»"
                )));
            }
        }
        let get = |name: &str| plan.at(name).map_or(Sql::Null, |i| sql(&cells[i]));
        let number = |name: &str, scale: u32| -> Sql {
            match plan.at(name).map(|i| (&cells[i], plan.columns[i].scale)) {
                Some((Cell::Num(n), s)) if s <= scale => Sql::Integer(n * 10i64.pow(scale - s)),
                _ => Sql::Null,
            }
        };
        let amount = match number("Сумма", 2) {
            Sql::Integer(n) => n,
            _ => 0,
        };
        self.c
            .prepare_cached(
                "INSERT INTO entry (period, doc, line, dt, ct, amount, qty_dt, qty_ct, org, note, active,
                     tax_dt, tax_ct, cur_dt, cur_ct, fx_dt, fx_ct, nu_dt, nu_ct)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11,
                     ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19)",
            )?
            .execute(params_from_iter([
                match get("Period") {
                    Sql::Null => Sql::Text(String::new()),
                    other => other,
                },
                get("Recorder"),
                get("LineNo"),
                get("AccountDt"),
                get("AccountCt"),
                Sql::Integer(amount),
                number("КоличествоDt", 3),
                number("КоличествоCt", 3),
                get("Организация"),
                get("Содержание"),
                get("Active"),
                get("НалоговоеНазначениеDt"),
                get("НалоговоеНазначениеCt"),
                get("ВалютаDt"),
                get("ВалютаCt"),
                number("ВалютнаяСуммаDt", 2),
                number("ВалютнаяСуммаCt", 2),
                number("СуммаНУDt", 2),
                number("СуммаНУCt", 2),
            ]))?;
        self.summary.entries += 1;
        Ok(())
    }

    fn entry_dim(&mut self, plan: &Plan, cells: &[Cell]) -> Result<()> {
        let get = |name: &str| plan.at(name).map_or(Sql::Null, |i| sql(&cells[i]));
        self.c
            .prepare_cached("INSERT INTO entry_dim VALUES (?1, ?2, ?3, ?4, ?5)")?
            .execute(params_from_iter([
                get("Recorder"),
                get("LineNo"),
                get("Correspond"),
                get("Kind"),
                get("Value"),
            ]))?;
        Ok(())
    }

    fn finish(&mut self, plan: &Plan, count: u64) -> Result<()> {
        if count == 0 || plan.insert.is_none() {
            return Ok(());
        }
        self.c
            .prepare_cached("INSERT INTO src_table VALUES (?1, ?2, ?3, ?4, ?5, ?6)")?
            .execute((
                plan.id as i64,
                &plan.sql_name,
                &plan.name,
                &plan.title,
                plan.kind,
                count as i64,
            ))?;
        for (pos, i) in plan.kept.iter().enumerate() {
            let column = &plan.columns[*i];
            self.c
                .prepare_cached("INSERT INTO src_column VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)")?
                .execute((
                    plan.id as i64,
                    pos as i64,
                    &column.field,
                    &plan.names[*i].0,
                    &plan.names[*i].1,
                    column.kind.map_or("", Kind::code),
                    column.scale,
                ))?;
            if let Some(kind) = plan.kinds[*i] {
                self.c
                    .prepare_cached("INSERT INTO src_role VALUES (?1, ?2, ?3)")?
                    .execute((plan.id as i64, pos as i64, kind))?;
            }
        }
        self.summary.tables += 1;
        self.summary.rows += count;
        Ok(())
    }
}

#[cfg(test)]
#[path = "import_tests.rs"]
mod tests;
