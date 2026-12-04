//! Картка будь-якого об'єкта: реквізити, табличні частини, проводки та рухи регістрів.
use crate::card::{entry_row, CardRow, ENTRY_COLUMNS};
use crate::{browse, hex, links, presentation, unhex};
use oblik_storage::rusqlite::{types::Value, Connection};
use oblik_storage::{Error, Result};
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct Section {
    pub title: String,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
    /// Куди веде кожна клітинка.
    pub links: Vec<Vec<Option<String>>>,
}

#[derive(Debug, Serialize)]
pub struct Field {
    pub name: String,
    pub value: String,
    pub link: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Document {
    pub title: String,
    /// Вид і назва таблиці об'єкта: «Довідник», «Контрагенти».
    pub kind: String,
    pub table: String,
    /// Це рахунок плану: для нього є картка рахунку.
    pub account: bool,
    /// Вид, якщо такі документи можна вводити (і копіювати).
    pub form: Option<String>,
    /// Введений у цій програмі: можна змінити й вилучити.
    pub own: bool,
    /// Друковані форми, які є в цього об'єкта.
    pub prints: Vec<crate::PrintForm>,
    pub fields: Vec<Field>,
    pub parts: Vec<Section>,
    pub entries: Vec<CardRow>,
    pub movements: Vec<Section>,
    /// Дата, чиї ставки діяли на нарахування; порожньо — показувати нема чого.
    pub rates_date: String,
}

struct Source {
    id: i64,
    sql_name: String,
    title: String,
    kind: String,
    name: String,
}

/// Індекс створюється за першої потреби; даних не змінює.
fn index(c: &Connection, table: i64, column: i64) -> Result<()> {
    c.execute_batch(&format!(
        "CREATE INDEX IF NOT EXISTS i{table}_{column} ON t{table} (c{column})"
    ))?;
    Ok(())
}

fn column(c: &Connection, table: i64, field: &str) -> Result<Option<i64>> {
    let mut q =
        c.prepare_cached("SELECT pos FROM src_column WHERE table_id = ?1 AND field = ?2")?;
    let mut found = q.query((table, field))?;
    Ok(match found.next()? {
        Some(r) => Some(r.get(0)?),
        None => None,
    })
}

/// Рядки таблиці, де колонка `field` посилається на документ.
fn related(c: &Connection, source: &Source, field: &str, id: &Value) -> Result<Option<Section>> {
    let Some(pos) = column(c, source.id, field)? else {
        return Ok(None);
    };
    index(c, source.id, pos)?;
    let found = browse::matching(c, source.id, pos, id, field)?;
    Ok((!found.rows.is_empty()).then(|| Section {
        title: source.title.clone(),
        columns: found.columns,
        rows: found.rows,
        links: found.links,
    }))
}

/// Останній день місяця нарахування: на нього беруться ставки.
fn month_end(c: &Connection, table: i64, id: &[u8]) -> Result<String> {
    let (Some(month), Some(key)) = (
        column(c, table, "МесяцНачисления")?,
        column(c, table, "ID")?,
    ) else {
        return Ok(String::new());
    };
    Ok(c.query_row(
        &format!(
            "SELECT date(substr(c{month}, 1, 10), 'start of month', '+1 month', '-1 day')
             FROM t{table} WHERE c{key} = ?1"
        ),
        [id],
        |r| r.get::<_, Option<String>>(0),
    )?
    .unwrap_or_default())
}

pub fn document(c: &Connection, id: &str) -> Result<Document> {
    links::ensure(c)?;
    let bytes = unhex(id)?;
    let value = Value::Blob(bytes.clone());
    let missing = || Error("Об'єкта немає в базі.".into());
    let table = links::table_of(c, &bytes)?.ok_or_else(missing)?;
    if table == links::ACCOUNTS {
        return account(c, &bytes);
    }
    let sources: Vec<Source> = c
        .prepare("SELECT id, sql_name, title, kind, name FROM src_table ORDER BY title")?
        .query_map([], |r| {
            Ok(Source {
                id: r.get(0)?,
                sql_name: r.get(1)?,
                title: r.get(2)?,
                kind: r.get(3)?,
                name: r.get(4)?,
            })
        })?
        .collect::<std::result::Result<_, _>>()?;
    let source = sources.iter().find(|s| s.id == table).ok_or_else(missing)?;
    let pos = column(c, source.id, "ID")?.ok_or_else(missing)?;
    index(c, source.id, pos)?;
    let mut found = browse::matching(c, source.id, pos, &value, "")?;
    let (row, row_links) = found
        .rows
        .pop()
        .zip(found.links.pop())
        .ok_or_else(missing)?;
    let fields = found
        .columns
        .into_iter()
        .zip(row)
        .zip(row_links)
        .filter(|((_, value), _)| !value.is_empty())
        .map(|((name, value), link)| Field {
            name,
            value,
            // посилання на самого себе нікуди не веде
            link: link.filter(|l| l != id),
        })
        .collect();

    let prefix = format!("{}.", source.sql_name);
    let mut parts = Vec::new();
    for part in sources.iter().filter(|s| s.sql_name.starts_with(&prefix)) {
        if let Some(mut section) = related(c, part, "_Owner", &value)? {
            // власник і так відомий
            section.title = part.title.rsplit(": ").next().unwrap_or(&part.title).into();
            parts.push(section);
        }
    }
    let mut movements = Vec::new();
    let mut entries = Vec::new();
    let mut form = None;
    let mut own = false;
    if source.kind == "Документ" {
        for register in sources.iter().filter(|s| s.kind.starts_with("Регістр")) {
            if register.sql_name.starts_with("AccRg") {
                continue; // проводки показуються окремо
            }
            if let Some(section) = related(c, register, "Recorder", &value)? {
                movements.push(section);
            }
        }

        c.execute_batch("CREATE INDEX IF NOT EXISTS entry_doc ON entry (doc, line)")?;
        let mut q = c.prepare(&format!(
            "SELECT {ENTRY_COLUMNS} FROM entry WHERE doc = ?1 AND active = 1 ORDER BY line"
        ))?;
        let mut found = q.query([&value])?;
        while let Some(r) = found.next()? {
            entries.push(entry_row(c, r)?);
        }
        form = crate::input::forms(c)?
            .iter()
            .any(|f| f.name == source.name)
            .then(|| source.name.clone());
        own = c.query_row(
            "SELECT count(*) FROM own_doc WHERE id = ?1",
            [&bytes],
            |r| r.get::<_, i64>(0),
        )? > 0;
    }
    let rates_date = if source.name == "НачислениеЗарплаты" {
        month_end(c, source.id, &bytes)?
    } else {
        String::new()
    };
    Ok(Document {
        rates_date,
        title: presentation(c, &bytes)?,
        kind: source.kind.clone(),
        table: source.title.clone(),
        account: false,
        form,
        own,
        prints: crate::print_forms(c, &bytes)?,
        fields,
        parts,
        entries,
        movements,
    })
}

fn account(c: &Connection, id: &[u8]) -> Result<Document> {
    let (code, title, parent, off): (String, String, Option<Vec<u8>>, bool) = c.query_row(
        "SELECT code, title, parent, off_balance FROM account WHERE id = ?1",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    )?;
    let field = |name: &str, value: String, link: Option<String>| Field {
        name: name.into(),
        value,
        link,
    };
    let mut fields = vec![
        field("Код", code.clone(), None),
        field("Найменування", title.clone(), None),
    ];
    if let Some(parent) = parent {
        let text = presentation(c, &parent)?;
        let link = links::table_of(c, &parent)?.map(|_| hex(&parent));
        fields.push(field("Група / батько", text, link));
    }
    if off {
        fields.push(field("Позабалансовий", "так".into(), None));
    }
    Ok(Document {
        title: format!("{code} {title}"),
        kind: "План рахунків".into(),
        table: "План рахунків".into(),
        account: true,
        form: None,
        own: false,
        prints: Vec::new(),
        fields,
        parts: Vec::new(),
        entries: Vec::new(),
        movements: Vec::new(),
        rates_date: String::new(),
    })
}
