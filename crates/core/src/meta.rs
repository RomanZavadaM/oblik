//! Опис перенесених таблиць за внутрішніми назвами, потрібний для запису документів.
use oblik_storage::rusqlite::{params_from_iter, types::Value, Connection, OptionalExtension};
use oblik_storage::Result;
use std::collections::HashMap;

pub(crate) struct Column {
    pub pos: i64,
}

pub(crate) struct Table {
    pub id: i64,
    pub title: String,
    columns: HashMap<String, Column>,
}

impl Table {
    pub fn column(&self, name: &str) -> Option<&Column> {
        self.columns.get(name)
    }

    /// Назва колонки в SQL; `NULL`, якщо такої немає.
    pub fn sql(&self, name: &str) -> String {
        self.column(name)
            .map_or("NULL".into(), |c| format!("c{}", c.pos))
    }

    /// Індекс за реквізитом; створюється за першої потреби.
    pub fn index(&self, c: &Connection, name: &str) -> Result<()> {
        if let Some(column) = self.column(name) {
            c.execute_batch(&format!(
                "CREATE INDEX IF NOT EXISTS i{0}_{1} ON t{0} (c{1})",
                self.id, column.pos
            ))?;
        }
        Ok(())
    }

    /// Рядки, де реквізит `name` дорівнює `value`: реквізит → значення.
    pub fn rows(
        &self,
        c: &Connection,
        name: &str,
        value: &Value,
    ) -> Result<Vec<HashMap<String, Value>>> {
        let Some(column) = self.column(name) else {
            return Ok(Vec::new());
        };
        let names: Vec<&String> = self.columns.keys().collect();
        let list: Vec<String> = names.iter().map(|n| self.sql(n)).collect();
        let order = self
            .column("LineNo")
            .map_or("rowid".to_string(), |c| format!("c{}", c.pos));
        let mut q = c.prepare(&format!(
            "SELECT {} FROM t{} WHERE c{} = ?1 ORDER BY {order}",
            list.join(","),
            self.id,
            column.pos
        ))?;
        let mut found = q.query([value])?;
        let mut out = Vec::new();
        while let Some(r) = found.next()? {
            let mut row = HashMap::new();
            for (i, n) in names.iter().enumerate() {
                row.insert((*n).clone(), r.get(i)?);
            }
            out.push(row);
        }
        Ok(out)
    }

    /// Додає рядок; реквізити, яких немає в таблиці, пропускаються.
    pub fn insert(&self, c: &Connection, values: Vec<(&str, Value)>) -> Result<()> {
        let mut names = Vec::new();
        let mut params = Vec::new();
        for (name, value) in values {
            if let Some(column) = self.column(name) {
                names.push(format!("c{}", column.pos));
                params.push(value);
            }
        }
        c.execute(
            &format!(
                "INSERT INTO t{} ({}) VALUES ({})",
                self.id,
                names.join(","),
                vec!["?"; names.len()].join(",")
            ),
            params_from_iter(params),
        )?;
        self.count(c)
    }

    /// Видаляє рядки, де реквізит `name` дорівнює `value`.
    pub fn delete(&self, c: &Connection, name: &str, value: &Value) -> Result<()> {
        if let Some(column) = self.column(name) {
            c.execute(
                &format!("DELETE FROM t{} WHERE c{} = ?1", self.id, column.pos),
                [value],
            )?;
            self.count(c)?;
        }
        Ok(())
    }

    /// Те саме, але лічильник рядків оновлюється лише коли щось вилучено.
    pub fn delete_if_any(&self, c: &Connection, name: &str, value: &Value) -> Result<()> {
        if let Some(column) = self.column(name) {
            let removed = c.execute(
                &format!("DELETE FROM t{} WHERE c{} = ?1", self.id, column.pos),
                [value],
            )?;
            if removed > 0 {
                self.count(c)?;
            }
        }
        Ok(())
    }

    fn count(&self, c: &Connection) -> Result<()> {
        c.execute(
            &format!(
                "UPDATE src_table SET rows = (SELECT count(*) FROM t{0}) WHERE id = {0}",
                self.id
            ),
            [],
        )?;
        Ok(())
    }
}

/// Таблиця за внутрішньою назвою та видом (`None` — будь-який).
pub(crate) fn table(c: &Connection, name: &str, kind: Option<&str>) -> Result<Option<Table>> {
    let found = c
        .query_row(
            "SELECT id, title FROM src_table WHERE name = ?1 AND (?2 IS NULL OR kind = ?2)",
            (name, kind),
            |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)),
        )
        .optional()?;
    found.map(|(id, title)| by_id(c, id, title)).transpose()
}

pub(crate) fn by_id(c: &Connection, id: i64, title: String) -> Result<Table> {
    let mut q = c.prepare_cached("SELECT name, pos FROM src_column WHERE table_id = ?1")?;
    let columns = q
        .query_map([id], |r| Ok((r.get(0)?, Column { pos: r.get(1)? })))?
        .collect::<std::result::Result<_, _>>()?;
    Ok(Table { id, title, columns })
}

/// Усі таблиці заданих видів: (внутрішня назва, таблиця).
pub(crate) fn of_kinds(c: &Connection, kinds: &[&str]) -> Result<Vec<(String, Table)>> {
    let mut q = c.prepare("SELECT id, title, name, kind FROM src_table")?;
    let found: Vec<(i64, String, String, String)> = q
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<std::result::Result<_, _>>()?;
    found
        .into_iter()
        .filter(|(.., kind)| kinds.contains(&kind.as_str()))
        .map(|(id, title, name, _)| Ok((name, by_id(c, id, title)?)))
        .collect()
}
