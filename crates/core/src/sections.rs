//! Розділи за функціями. Список лежить у `sections.txt` і змінюється без правки коду.
use crate::browse::{tables, TableInfo};
use oblik_storage::rusqlite::Connection;
use oblik_storage::Result;
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct Group {
    pub title: String,
    pub tables: Vec<TableInfo>,
}

#[derive(Debug, Serialize)]
pub struct AppSection {
    pub title: String,
    pub groups: Vec<Group>,
}

fn group_of(kind: &str) -> &'static str {
    match kind {
        "Документ" => "Документи",
        "Довідник" | "План видів характеристик" | "План видів розрахунку" => {
            "Довідники"
        }
        k if k.starts_with("Регістр") => "Регістри",
        _ => "Інше",
    }
}

fn add(section: &mut AppSection, table: TableInfo) {
    let title = group_of(&table.kind);
    match section.groups.iter_mut().find(|g| g.title == title) {
        Some(g) => g.tables.push(table),
        None => section.groups.push(Group {
            title: title.into(),
            tables: vec![table],
        }),
    }
}

/// Розділи з даними бази. Документи, яких немає в списку, — в «Інших документах»;
/// усі довідники — у «Довідниках».
pub fn sections(c: &Connection) -> Result<Vec<AppSection>> {
    let all = tables(c)?;
    let mut used = std::collections::HashSet::new();
    let mut out: Vec<AppSection> = Vec::new();
    for line in include_str!("../sections.txt").lines().map(str::trim) {
        if let Some(title) = line.strip_prefix("= ") {
            out.push(AppSection {
                title: title.into(),
                groups: Vec::new(),
            });
        } else if !line.is_empty() && !line.starts_with('#') {
            let Some(section) = out.last_mut() else {
                continue;
            };
            // однакова назва може бути в довідника й регістру; табличні частини не показуються
            for t in all
                .iter()
                .filter(|t| t.name == line && t.kind != "Таблична частина")
            {
                used.insert(t.id);
                add(section, t.clone());
            }
        }
    }
    for section in &mut out {
        section.groups.sort_by_key(|g| match g.title.as_str() {
            "Документи" => 0,
            "Довідники" => 1,
            _ => 2,
        });
    }
    let mut rest = AppSection {
        title: "Інші документи".into(),
        groups: Vec::new(),
    };
    let mut catalogs = AppSection {
        title: "Довідники".into(),
        groups: Vec::new(),
    };
    for t in &all {
        if t.name.starts_with("Удалить") {
            continue;
        }
        if t.kind == "Документ" && !used.contains(&t.id) {
            add(&mut rest, t.clone());
        } else if t.kind == "Довідник" {
            add(&mut catalogs, t.clone());
        }
    }
    out.push(rest);
    out.push(catalogs);
    out.retain(|s| !s.groups.is_empty());
    Ok(out)
}
