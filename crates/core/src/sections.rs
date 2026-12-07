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

// Довідники за тим, хто і як часто їх веде.
// Щодня веде бухгалтер:
const DAILY: &[&str] = &[
    "Контрагенты",
    "ДоговорыКонтрагентов",
    "Номенклатура",
    "Сотрудники",
    "СотрудникиОрганизаций",
    "ФизическиеЛица",
    "ОсновныеСредства",
    "НематериальныеАктивы",
    "Склады",
    "БанковскиеСчета",
];
// налаштовують один раз і змінюють зрідка:
const SETUP: &[&str] = &[
    "Организации",
    "ПодразделенияОрганизаций",
    "Подразделения",
    "Должности",
    "НоменклатурныеГруппы",
    "СтатьиЗатрат",
    "СтатьиДоходов",
    "СтатьиДвиженияДенежныхСредств",
    "Начисления",
    "Удержания",
    "СпособыОтраженияЗарплатыВРеглУчете",
    "ТиповыеОперации",
    "ТипыЦенНоменклатуры",
];
// спільні переліки, які майже не редагують:
const CLASSIFIERS: &[&str] = &[
    "Банки",
    "Валюты",
    "КлассификаторЕдиницИзмерения",
    "КлассификаторКОАТУУ",
    "КодыУКТВЭД",
    "ВидыДоходовНДФЛ",
    "НалоговыеИнспекции",
    "СтатьиНалоговыхДеклараций",
    "НалоговыеНазначенияАктивовИЗатрат",
    "ПроизводственныеКалендари",
    "ГрафикиРаботы",
    "Налоги",
];

const CATALOG_ORDER: [&str; 4] = [
    "Щоденні",
    "Налаштування обліку",
    "Класифікатори",
    "Інші й службові",
];

fn catalog_group(name: &str) -> &'static str {
    match name {
        n if DAILY.contains(&n) => "Щоденні",
        n if SETUP.contains(&n) => "Налаштування обліку",
        n if CLASSIFIERS.contains(&n) => "Класифікатори",
        _ => "Інші й службові",
    }
}

fn add(section: &mut AppSection, table: TableInfo) {
    let title = group_of(&table.kind);
    put(section, title, table);
}

fn put(section: &mut AppSection, title: &str, table: TableInfo) {
    match section.groups.iter_mut().find(|g| g.title == title) {
        Some(g) => g.tables.push(table),
        None => section.groups.push(Group {
            title: title.into(),
            tables: vec![table],
        }),
    }
}

/// Розділи з даними бази. Документи, яких немає в списку, — в «Інших документах»;
/// усі довідники — у «Довідниках», поділені за тим, хто їх веде.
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
            put(&mut catalogs, catalog_group(&t.name), t.clone());
        }
    }
    catalogs
        .groups
        .sort_by_key(|g| CATALOG_ORDER.iter().position(|title| *title == g.title));
    out.push(rest);
    out.push(catalogs);
    out.retain(|s| !s.groups.is_empty());
    Ok(out)
}
