//! Перенесення власних даних програми в базу, наново завантажену з 1С.
//!
//! Повторне завантаження створює нову базу. Тут у неї переносяться накази, табель,
//! налаштування, документи, військовий облік і правки, введені в програмі. Зв'язок — за ідентифікаторами 1С.
//! Те, чому в новій базі немає відповідника або що схоже на вже введене в 1С,
//! не переноситься, а потрапляє в перелік; стара база не змінюється.

use crate::orders::{self, Order, OrderItem};
use crate::salary::{title, to_key, value};
use crate::{date_ua, hire, input, links, meta, policy};
use oblik_storage::rusqlite::{params_from_iter, types::Value, Connection};
use oblik_storage::{Error, Result};
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, Default, Serialize)]
pub struct Transfer {
    /// (що, скільки перенесено)
    pub done: Vec<(String, usize)>,
    /// Що не перенесено і чому; перевірити вручну.
    pub skipped: Vec<Skipped>,
    /// Копія нової бази, якою вона була до перенесення.
    pub backup: String,
}

#[derive(Debug, Serialize)]
pub struct Skipped {
    pub what: String,
    /// Речення зі словника; `what` показується перед ним.
    pub why: String,
}

const NOBODY: &str = "У новій базі немає такого працівника.";
const NAMESAKE: &str =
    "У новій базі вже є особа з таким іменем: перевірте і прийміть наказом вручну.";
const SIMILAR: &str = "Схожий документ уже є в даних 1С: перевірте, чи це не той самий.";
const NO_UNIT: &str = "Підрозділу немає в новій базі: вкажіть його знову.";
const CHANGED: &str = "У даних 1С тут уже інше значення: перевірте вручну.";

fn skip(report: &mut Transfer, what: impl Into<String>, why: impl Into<String>) {
    report.skipped.push(Skipped {
        what: what.into(),
        why: why.into(),
    });
}

fn count(report: &mut Transfer, what: &str, n: usize) {
    if n > 0 {
        report.done.push((what.into(), n));
    }
}

/// Усі рядки власної таблиці.
fn rows(c: &Connection, sql: &str) -> Result<Vec<Vec<Value>>> {
    let mut q = c.prepare(sql)?;
    let width = q.column_count();
    let found = q
        .query_map([], |r| (0..width).map(|i| r.get(i)).collect())?
        .collect::<std::result::Result<_, _>>()?;
    Ok(found)
}

fn put(c: &Connection, table: &str, columns: &str, row: &[Value]) -> Result<()> {
    let marks = vec!["?"; row.len()].join(",");
    c.execute(
        &format!("INSERT OR REPLACE INTO {table} ({columns}) VALUES ({marks})"),
        params_from_iter(row),
    )?;
    Ok(())
}

fn blob(v: &Value) -> Vec<u8> {
    match v {
        Value::Blob(b) => b.clone(),
        _ => Vec::new(),
    }
}

fn string(v: &Value) -> String {
    match v {
        Value::Text(t) => t.clone(),
        _ => String::new(),
    }
}

fn has(c: &Connection, table: &str, id: &[u8]) -> Result<bool> {
    Ok(match meta::table(c, table, None)? {
        Some(t) => !t.rows(c, "ID", &Value::Blob(id.to_vec()))?.is_empty(),
        None => false,
    })
}

fn name_of(c: &Connection, id: &[u8]) -> Result<String> {
    title(c, &Value::Blob(id.to_vec()))
}

/// Переносити можна лише в базу того самого підприємства, ще без власних даних.
fn check(from: &Connection, to: &Connection) -> Result<()> {
    if let (Some(old), Some(new)) = (orders::organization(from)?, orders::organization(to)?) {
        if old != new && !has(to, "Организации", &old)? {
            return Err(Error("Це бази різних підприємств.".into()));
        }
    }
    let own: i64 = to.query_row(
        "SELECT (SELECT count(*) FROM own_doc) + (SELECT count(*) FROM hr_order)
              + (SELECT count(*) FROM timesheet) + (SELECT count(*) FROM regime)
              + (SELECT count(*) FROM absence) + (SELECT count(*) FROM param)
              + (SELECT count(*) FROM print_edit) + (SELECT count(*) FROM policy_log)
              + (SELECT count(*) FROM report_archive) + (SELECT count(*) FROM military_import)
              + (SELECT count(*) FROM military_profile)",
        [],
        |r| r.get(0),
    )?;
    if own > 0 {
        return Err(Error(
            "У цій базі вже є власні дані: переносити можна лише в щойно завантажену.".into(),
        ));
    }
    Ok(())
}

/// Той самий працівник, уже заведений у 1С: (співробітник, особа).
fn in_source(to: &Connection, item: &OrderItem) -> Result<Option<(Vec<u8>, Vec<u8>)>> {
    let Some(staff) = meta::table(to, "Сотрудники", None)? else {
        return Ok(None);
    };
    let person_of = |row: &std::collections::HashMap<String, Value>| {
        row.get("ФизическоеЛицо").map(blob).unwrap_or_default()
    };
    let employee = blob(&value(&item.employee)?);
    if let Some(row) = staff
        .rows(to, "ID", &Value::Blob(employee.clone()))?
        .first()
    {
        return Ok(Some((employee, person_of(row))));
    }
    let mut people = Vec::new();
    if !item.tax_code.is_empty() {
        if let Some(t) = meta::table(to, "ФизическиеЛица", None)? {
            for row in t.rows(to, "КодПоДРФО", &Value::Text(item.tax_code.clone()))? {
                people.push(row.get("ID").map(blob).unwrap_or_default());
            }
        }
    }
    // особу з довідника могли прийняти й у 1С тією самою датою
    let known = !item.new_person && !item.person.is_empty();
    if known {
        people.push(blob(&value(&item.person)?));
    }
    for person in people {
        let key = Value::Blob(person.clone());
        for row in staff.rows(to, "ФизическоеЛицо", &key)? {
            let id = row.get("ID").map(blob).unwrap_or_default();
            let same_day = match meta::table(to, hire::STAFF, None)? {
                Some(t) => t
                    .rows(to, "Сотрудник", &Value::Blob(id.clone()))?
                    .iter()
                    .any(|r| {
                        string(r.get("ДатаПриема").unwrap_or(&Value::Null)).starts_with(&item.since)
                    }),
                None => false,
            };
            // новий у програмі податковий номер, знайдений у 1С, — це та сама людина
            if !known || same_day {
                return Ok(Some((id, person)));
            }
        }
    }
    Ok(None)
}

fn namesake(to: &Connection, name: &str) -> Result<bool> {
    Ok(match meta::table(to, "ФизическиеЛица", None)? {
        Some(t) => !t
            .rows(to, "Description", &Value::Text(name.into()))?
            .is_empty(),
        None => false,
    })
}

/// Табельний номер зі старої бази, якщо в новій він вільний.
fn keep_code(from: &Connection, to: &Connection, employee: &[u8]) -> Result<()> {
    let (Some(old), Some(new)) = (
        meta::table(from, "Сотрудники", None)?,
        meta::table(to, "Сотрудники", None)?,
    ) else {
        return Ok(());
    };
    if new.column("Code").is_none() {
        return Ok(());
    }
    let id = Value::Blob(employee.to_vec());
    let Some(code) = old
        .rows(from, "ID", &id)?
        .first()
        .and_then(|r| r.get("Code").cloned())
    else {
        return Ok(());
    };
    if new.rows(to, "Code", &code)?.is_empty() {
        to.execute(
            &format!(
                "UPDATE t{} SET {} = ?1 WHERE {} = ?2",
                new.id,
                new.sql("Code"),
                new.sql("ID")
            ),
            (&code, &id),
        )?;
    }
    Ok(())
}

/// Старий ідентифікатор співробітника → ідентифікатор того самого в новій базі.
type Replaced = BTreeMap<Vec<u8>, Vec<u8>>;

/// Накази про прийняття: створюють працівників. Повертає заміни старих ідентифікаторів.
fn hires(
    from: &Connection,
    to: &Connection,
    all: &[Order],
    report: &mut Transfer,
) -> Result<(Replaced, Vec<Order>)> {
    let mut replaced = BTreeMap::new();
    let mut out = Vec::new();
    for order in all.iter().filter(|o| o.kind == orders::HIRE) {
        let mut order = order.clone();
        let mut items = Vec::new();
        for mut item in order.items.drain(..) {
            let old = blob(&value(&item.employee)?);
            if let Some((employee, person)) = in_source(to, &item)? {
                if employee != old {
                    replaced.insert(old, employee.clone());
                }
                item.employee = to_key(&Value::Blob(employee));
                item.person = to_key(&Value::Blob(person));
                item.new_person = false;
                item.linked = true;
                items.push(item);
                continue;
            }
            let person = blob(&value(&item.person)?);
            let there = has(to, "ФизическиеЛица", &person)?;
            if item.new_person && !there && namesake(to, &item.name)? {
                skip(report, item.name.clone(), NAMESAKE);
                continue;
            }
            if !item.new_person && !there {
                skip(report, item.name.clone(), NOBODY);
                continue;
            }
            // особа вже прийшла з 1С (за ідентифікатором): удруге не створюється
            item.new_person &= !there;
            let department = blob(&value(&item.department)?);
            if !department.is_empty() && meta_ref(to, &department)?.is_none() {
                item.department.clear();
                skip(report, item.name.clone(), NO_UNIT);
            }
            let tx = to.unchecked_transaction()?;
            hire::apply(&tx, &mut item)?;
            keep_code(from, &tx, &old)?;
            tx.commit()?;
            items.push(item);
        }
        if !items.is_empty() {
            order.items = items;
            out.push(order);
        }
    }
    Ok((replaced, out))
}

fn meta_ref(c: &Connection, id: &[u8]) -> Result<Option<String>> {
    use oblik_storage::rusqlite::OptionalExtension;
    Ok(
        c.query_row("SELECT text FROM ref WHERE id = ?1", [id], |r| r.get(0))
            .optional()?,
    )
}

/// Працівник нової бази для старого ідентифікатора.
struct People<'a> {
    from: &'a Connection,
    to: &'a Connection,
    replaced: Replaced,
    lost: BTreeMap<Vec<u8>, usize>,
}

impl People<'_> {
    fn find(&mut self, old: &[u8]) -> Result<Option<Vec<u8>>> {
        let id = self.replaced.get(old).cloned().unwrap_or(old.to_vec());
        if has(self.to, "Сотрудники", &id)? {
            return Ok(Some(id));
        }
        *self.lost.entry(old.to_vec()).or_default() += 1;
        Ok(None)
    }

    fn report(&self, report: &mut Transfer) -> Result<()> {
        for (id, n) in &self.lost {
            skip(report, format!("{} ({n})", name_of(self.from, id)?), NOBODY);
        }
        Ok(())
    }
}

fn staff_data(people: &mut People, report: &mut Transfer) -> Result<()> {
    for (table, columns, label) in [
        (
            "regime",
            "employee, since, kind, hours, work, rest, period",
            "Режими роботи",
        ),
        (
            "timesheet",
            "employee, date, code, minutes, night, evening, overtime, planned",
            "Відмітки табеля",
        ),
        (
            "absence",
            "employee, since, till, code, basis",
            "Тривалі відсутності",
        ),
    ] {
        let mut n = 0;
        let tx = people.to.unchecked_transaction()?;
        for mut row in rows(people.from, &format!("SELECT {columns} FROM {table}"))? {
            if let Some(employee) = people.find(&blob(&row[0]))? {
                row[0] = Value::Blob(employee);
                put(&tx, table, columns, &row)?;
                n += 1;
            }
        }
        tx.commit()?;
        count(report, label, n);
    }
    Ok(())
}

fn hr_orders(
    people: &mut People,
    all: Vec<Order>,
    hired: Vec<Order>,
    report: &mut Transfer,
) -> Result<()> {
    let mut list: Vec<Order> = all.into_iter().filter(|o| o.kind != orders::HIRE).collect();
    for order in &mut list {
        let mut items = Vec::new();
        for mut item in order.items.drain(..) {
            if order.kind == orders::TRANSFER {
                // посади з наказу в довіднику нової бази може не бути
                if !item.position.is_empty() {
                    hire::named(people.to, "Должности", &item.position)?;
                }
                let unit = blob(&value(&item.department)?);
                if !unit.is_empty() && meta_ref(people.to, &unit)?.is_none() {
                    item.department.clear();
                    skip(report, item.name.clone(), NO_UNIT);
                }
            }
            if let Some(employee) = people.find(&blob(&value(&item.employee)?))? {
                item.employee = to_key(&Value::Blob(employee));
                items.push(item);
            }
        }
        order.items = items;
    }
    list.extend(hired);
    list.retain(|o| !o.items.is_empty());
    let tx = people.to.unchecked_transaction()?;
    for order in &list {
        // номер запису зберігається: за ним лежать правки друку
        orders::store(&tx, order.id, order)?;
    }
    tx.commit()?;
    count(report, "Кадрові накази", list.len());
    Ok(())
}

fn documents(from: &Connection, to: &Connection, report: &mut Transfer) -> Result<()> {
    let mut list = Vec::new();
    for row in rows(from, "SELECT id FROM own_doc ORDER BY saved, rowid")? {
        if let Some(mut doc) = input::own(from, &crate::hex(&blob(&row[0])))? {
            doc.titles.clear();
            list.push(doc);
        }
    }
    // раніші за датою — першими: від них залежать партії товарів і виплати
    list.sort_by(|a, b| (&a.date, &a.time).cmp(&(&b.date, &b.time)));
    let mut n = 0;
    for doc in list {
        let id = crate::unhex(&doc.id)?;
        let what = format!(
            "{} ({})",
            meta_ref(from, &id)?.unwrap_or_else(|| doc.form.clone()),
            date_ua(&doc.date)
        );
        if input::similar(from, to, &doc)? {
            skip(report, what, SIMILAR);
            continue;
        }
        match input::restore(to, &doc) {
            Ok(()) => n += 1,
            Err(e) => skip(report, what, e.0),
        }
    }
    count(report, "Документи", n);
    Ok(())
}

fn registers(from: &Connection, to: &Connection, report: &mut Transfer) -> Result<()> {
    let mut n = 0;
    for row in rows(from, "SELECT entry FROM policy_log ORDER BY id")? {
        let entry = string(&row[0]);
        match policy::replay(to, &entry)? {
            policy::Replayed::Done => n += 1,
            policy::Replayed::Present => {}
            policy::Replayed::Conflict(what) => skip(report, what, CHANGED),
        }
    }
    count(report, "Зміни облікової політики", n);
    Ok(())
}

/// Збережені примірники звітів переходять без перерахунку, з тими самими номерами.
fn archive(from: &Connection, to: &Connection, report: &mut Transfer) -> Result<()> {
    let columns = "id, created, title, params, body, lines";
    let sql = format!("SELECT {columns} FROM report_archive ORDER BY id");
    let copies = rows(from, &sql)?;
    for row in &copies {
        put(to, "report_archive", columns, row)?;
    }
    count(report, "Архів звітів", copies.len());
    Ok(())
}

fn print_edits(from: &Connection, to: &Connection, report: &mut Transfer) -> Result<()> {
    let columns = "doc, form, html, source, saved";
    let mut n = 0;
    let mut lost = 0;
    for row in rows(from, &format!("SELECT {columns} FROM print_edit"))? {
        let doc = blob(&row[0]);
        let there = if let Some(id) = doc.strip_prefix(b"hr:") {
            let id: i64 = String::from_utf8_lossy(id).parse().unwrap_or(0);
            to.query_row("SELECT count(*) FROM hr_order WHERE id = ?1", [id], |r| {
                r.get::<_, i64>(0)
            })? > 0
        } else {
            doc.starts_with(b"ts:") || meta_ref(to, &doc)?.is_some()
        };
        if there {
            put(to, "print_edit", columns, &row)?;
            n += 1;
        } else {
            lost += 1;
        }
    }
    count(report, "Правки друкованих форм", n);
    if lost > 0 {
        skip(
            report,
            format!("{lost}"),
            "Правки друку документів, яких немає в новій базі.",
        );
    }
    Ok(())
}

/// Особа в новій базі: той самий ідентифікатор, інакше єдина з тим самим податковим номером.
fn same_person(from: &Connection, to: &Connection, id: &[u8]) -> Result<Option<Vec<u8>>> {
    if has(to, "ФизическиеЛица", id)? {
        return Ok(Some(id.to_vec()));
    }
    let (Some(old), Some(new)) = (
        meta::table(from, "ФизическиеЛица", None)?,
        meta::table(to, "ФизическиеЛица", None)?,
    ) else {
        return Ok(None);
    };
    let code = old
        .rows(from, "ID", &Value::Blob(id.to_vec()))?
        .first()
        .map(|r| string(r.get("КодПоДРФО").unwrap_or(&Value::Null)))
        .unwrap_or_default();
    if code.is_empty() {
        return Ok(None);
    }
    Ok(match &new.rows(to, "КодПоДРФО", &Value::Text(code))?[..] {
        [one] => one.get("ID").map(blob),
        _ => None,
    })
}

/// Військовий облік: журнал імпортів, профілі та знімки значень.
fn military(from: &Connection, to: &Connection, report: &mut Transfer) -> Result<()> {
    let journal = "id, kind, file, sha256, imported, mode, total, matched, updated, skipped";
    let profile = "person, registry_id, account_type, account_status, reservist, booking, \
                   booking_until, deferment_reason, deferment_until, military_rank, specialty, \
                   authority, service, source, checked";
    let history = "person, import_id, row_no, fingerprint, snapshot, imported";
    let tx = to.unchecked_transaction()?;
    for row in rows(from, &format!("SELECT {journal} FROM military_import"))? {
        put(&tx, "military_import", journal, &row)?;
    }
    let snapshots = rows(
        from,
        &format!("SELECT {history} FROM military_history ORDER BY id"),
    )?;
    let mut n = 0;
    for mut row in rows(from, &format!("SELECT {profile} FROM military_profile"))? {
        let old = blob(&row[0]);
        let Some(person) = same_person(from, &tx, &old)? else {
            skip(report, name_of(from, &old)?, NOBODY);
            continue;
        };
        row[0] = Value::Blob(person.clone());
        put(&tx, "military_profile", profile, &row)?;
        for line in snapshots.iter().filter(|line| blob(&line[0]) == old) {
            let mut line = line.clone();
            line[0] = Value::Blob(person.clone());
            put(&tx, "military_history", history, &line)?;
        }
        n += 1;
    }
    tx.commit()?;
    count(report, "Військовий облік", n);
    Ok(())
}

fn move_data(from: &Connection, to: &Connection) -> Result<Transfer> {
    check(from, to)?;
    links::ensure(to)?;
    let mut report = Transfer::default();

    let columns = "section, series, since, field, value";
    let params = rows(from, &format!("SELECT {columns} FROM param"))?;
    for row in &params {
        put(to, "param", columns, row)?;
    }
    count(&mut report, "Записи облікової політики", params.len());
    registers(from, to, &mut report)?;

    let mut all = Vec::new();
    for row in rows(from, "SELECT id FROM hr_order ORDER BY id")? {
        if let Value::Integer(id) = row[0] {
            all.push(orders::order(from, id)?);
        }
    }
    let (replaced, hired) = hires(from, to, &all, &mut report)?;
    let mut people = People {
        from,
        to,
        replaced,
        lost: BTreeMap::new(),
    };
    hr_orders(&mut people, all, hired, &mut report)?;
    staff_data(&mut people, &mut report)?;
    people.report(&mut report)?;
    documents(from, to, &mut report)?;
    print_edits(from, to, &mut report)?;
    archive(from, to, &mut report)?;
    military(from, to, &mut report)?;

    // заборону закритого періоду ставимо останньою, щоб вона не завадила перенесенню
    let kept = rows(
        from,
        // source.1cd.sha256 залишається від нового імпорту, інакше старий
        // відбиток дозволив би запис у невідповідну копію.
        "SELECT key, value FROM settings
         WHERE key IN ('logo', 'lock', 'martial_from', 'martial_to')
            OR key GLOB 'report.v1.*'",
    )?;
    for row in &kept {
        put(to, "settings", "key, value", row)?;
    }
    count(&mut report, "Налаштування", kept.len());
    Ok(report)
}

/// Переносить власні дані з бази `old` у щойно завантажену `new`.
/// Робота йде в копії; `new` замінюється лише після успіху, попередня лишається поруч.
pub fn transfer(old: &Path, new: &Path) -> Result<Transfer> {
    if std::fs::canonicalize(old)? == std::fs::canonicalize(new)? {
        return Err(Error("Виберіть іншу базу, не цю саму.".into()));
    }
    let backup = new.with_extension("до-перенесення.oblik");
    if backup.exists() {
        return Err(Error("Файл копії вже існує. Виберіть іншу назву.".into()));
    }
    let work = new.with_extension("перенесення.tmp");
    if work.exists() {
        std::fs::remove_file(&work)?;
    }
    let from = oblik_storage::open(old)?;
    oblik_storage::backup(new, &work)?;
    let moved = oblik_storage::open(&work).and_then(|to| move_data(&from, &to));
    let mut report = match moved {
        Ok(report) => report,
        Err(e) => {
            let _ = std::fs::remove_file(&work);
            return Err(e);
        }
    };
    std::fs::rename(new, &backup)?;
    if let Err(e) = std::fs::rename(&work, new) {
        std::fs::rename(&backup, new)?;
        return Err(e.into());
    }
    report.backup = backup.display().to_string();
    Ok(report)
}
