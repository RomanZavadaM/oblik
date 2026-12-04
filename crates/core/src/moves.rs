//! Переведення за наказами: посада, підрозділ і оклад працівника на дату.
//!
//! Перенесені з 1С кадрові дані не мають дати, тож накази їх не переписують:
//! зміна накладається на них з дати переведення, а попередні місяці лишаються як були.

use crate::input::parse_scaled;
use oblik_storage::rusqlite::{types::Value, Connection, OptionalExtension};
use oblik_storage::Result;
use std::collections::BTreeMap;

/// Що змінилося порівняно з даними бази; порожнє поле — без змін.
#[derive(Debug, Default, Clone, PartialEq)]
pub(crate) struct Job {
    pub position: Option<Vec<u8>>,
    pub department: Option<Vec<u8>>,
    /// У копійках.
    pub salary: Option<i64>,
}

/// Працівник, дата, посада, підрозділ, оклад — як записано в наказі.
type Row = (Vec<u8>, String, String, Option<Vec<u8>>, String);

#[derive(Debug, Default)]
pub(crate) struct Moves(BTreeMap<Vec<u8>, Vec<(String, Job)>>);

impl Moves {
    pub fn read(c: &Connection) -> Result<Self> {
        let rows: Vec<Row> = c
            .prepare_cached(
                "SELECT i.employee, i.since, i.position, i.department, i.salary
                 FROM hr_item i JOIN hr_order o ON o.id = i.order_id
                 WHERE o.kind = 'transfer' ORDER BY i.since, o.id",
            )?
            .query_map([], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
            })?
            .collect::<std::result::Result<_, _>>()?;
        let mut out: BTreeMap<Vec<u8>, Vec<(String, Job)>> = BTreeMap::new();
        for (employee, since, position, department, salary) in rows {
            let job = Job {
                position: match position.as_str() {
                    "" => None,
                    name => position_id(c, name)?,
                },
                department: department.filter(|d| !d.is_empty()),
                salary: parse_scaled(&salary, 2).ok().filter(|s| *s > 0),
            };
            out.entry(employee).or_default().push((since, job));
        }
        Ok(Moves(out))
    }

    /// Чинне на дату: кожне поле — з останнього наказу, що його змінив.
    pub fn on(&self, employee: &Value, date: &str) -> Job {
        let mut job = Job::default();
        let Value::Blob(id) = employee else {
            return job;
        };
        for (since, change) in self.0.get(id).into_iter().flatten() {
            if since.as_str() > date {
                break;
            }
            job.position = change.position.clone().or(job.position);
            job.department = change.department.clone().or(job.department);
            job.salary = change.salary.or(job.salary);
        }
        job
    }

    /// Проміжки `from`–`to` з незмінними умовами: (перший день, останній, умови).
    pub fn split(&self, employee: &Value, from: &str, to: &str) -> Vec<(String, String, Job)> {
        let mut starts = vec![from.to_string()];
        if let Value::Blob(id) = employee {
            for (since, _) in self.0.get(id).into_iter().flatten() {
                if since.as_str() > from && since.as_str() <= to && starts.last() != Some(since) {
                    starts.push(since.clone());
                }
            }
        }
        (0..starts.len())
            .map(|i| {
                let first = starts[i].clone();
                let last = match starts.get(i + 1) {
                    Some(next) => day_before(next),
                    None => to.to_string(),
                };
                let job = self.on(employee, &first);
                (first, last, job)
            })
            .collect()
    }
}

/// Попередній день того самого місяця (`YYYY-MM-DD`, не перше число).
fn day_before(date: &str) -> String {
    let day: u32 = date.get(8..10).and_then(|d| d.parse().ok()).unwrap_or(2);
    format!("{}{:02}", &date[..8], day.saturating_sub(1))
}

fn position_id(c: &Connection, name: &str) -> Result<Option<Vec<u8>>> {
    let Some(t) = crate::meta::table(c, "Должности", None)? else {
        return Ok(None);
    };
    Ok(c.query_row(
        &format!(
            "SELECT {} FROM t{} WHERE {} = ?1 LIMIT 1",
            t.sql("ID"),
            t.id,
            t.sql("Description")
        ),
        [name],
        |r| r.get(0),
    )
    .optional()?)
}
