//! Облікова політика: дані підприємства, оподаткування та ставки з датою дії.
//!
//! Усе, що змінюється під час роботи, зберігається рядом записів «діє з»: попередні
//! значення не переписуються, і на документ діє те, що чинне на його дату. Де в базі
//! 1С такий ряд уже є (регістр відомостей), правиться саме він, і розрахунки бачать
//! зміну без окремого коду. Чого рядом у 1С немає, лежить у власній таблиці `param`.

use crate::input::{self, parse_scaled};
use crate::meta;
use crate::salary::{Record, Src};
use crate::{check_date, date_ua, links, scaled, shown, unkey, Choice};
use oblik_storage::rusqlite::{params_from_iter, types::Value, Connection, OptionalExtension};
use oblik_storage::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Text,
    Flag,
    Money,
    /// У базі лежить часткою (0,18), показується відсотками.
    Share,
    /// У базі лежить відсотками.
    Percent,
    Ref,
    Date,
}

impl Kind {
    fn code(self) -> &'static str {
        match self {
            Kind::Text => "text",
            Kind::Flag => "flag",
            Kind::Money => "money",
            Kind::Share | Kind::Percent => "percent",
            Kind::Ref => "ref",
            Kind::Date => "date",
        }
    }
}

enum Source {
    /// Регістр відомостей перенесеної бази; ряди розрізняються вимірами `series`.
    Register {
        name: &'static str,
        series: &'static [&'static str],
    },
    /// Власна історія програми; `per_organization` — окремий ряд на кожну організацію.
    Own { per_organization: bool },
    /// Строк воєнного стану: один проміжок у налаштуваннях бази.
    Martial,
}

struct Def {
    key: &'static str,
    title: &'static str,
    source: Source,
    fields: &'static [(&'static str, &'static str, Kind)],
}

const SECTIONS: &[Def] = &[
    Def {
        key: "org",
        title: "Дані підприємства",
        source: Source::Own {
            per_organization: true,
        },
        fields: &[
            ("name_full", "Повна назва", Kind::Text),
            ("name", "Скорочена назва", Kind::Text),
            ("code", "Код ЄДРПОУ", Kind::Text),
            ("address", "Юридична адреса", Kind::Text),
            ("phone", "Телефон", Kind::Text),
        ],
    },
    Def {
        key: "codes",
        title: "Реєстраційні дані та коди",
        source: Source::Register {
            name: "КодыОрганизации",
            series: &["Организация"],
        },
        fields: &[
            ("ИНН", "Індивідуальний податковий номер", Kind::Text),
            (
                "НомерСвидетельства",
                "Номер свідоцтва платника ПДВ",
                Kind::Text,
            ),
            ("НалоговаяИнспекция", "Податкова інспекція", Kind::Ref),
            ("КодКВЕД", "КВЕД", Kind::Text),
            ("КодКОАТУУ", "КОАТУУ", Kind::Text),
            ("КодКАТОТТГ", "КАТОТТГ", Kind::Text),
            ("КодКФВ", "КФВ", Kind::Text),
            ("КодОПФГ", "КОПФГ", Kind::Text),
            ("НомерРегистрации", "Номер реєстрації", Kind::Text),
            ("ДатаРегистрации", "Дата реєстрації", Kind::Date),
            (
                "НомерРегистрацииПФ",
                "Реєстраційний номер у ПФУ",
                Kind::Text,
            ),
        ],
    },
    Def {
        key: "officials",
        title: "Відповідальні особи",
        source: Source::Register {
            name: "ОтветственныеЛицаОрганизаций",
            series: &["СтруктурнаяЕдиница", "ОтветственноеЛицо"],
        },
        fields: &[
            ("ФизическоеЛицо", "Особа", Kind::Ref),
            ("Должность", "Посада", Kind::Ref),
        ],
    },
    Def {
        key: "taxation",
        title: "Оподаткування та облік",
        source: Source::Register {
            name: "УчетнаяПолитикаОрганизаций",
            series: &["Организация"],
        },
        fields: &[
            (
                "ПлательщикНалогаНаПрибыль",
                "Платник податку на прибуток",
                Kind::Flag,
            ),
            (
                "ПлательщикЕдиногоНалога",
                "Платник єдиного податку",
                Kind::Flag,
            ),
            (
                "ГруппаПлательщикаЕдиногоНалога",
                "Група платника єдиного податку",
                Kind::Ref,
            ),
            ("СхемаНалогообложения", "Схема оподаткування", Kind::Ref),
            ("ПлательщикНДС", "Платник ПДВ", Kind::Flag),
            (
                "ПлательщикНДСПриостановлен",
                "Реєстрацію платника ПДВ призупинено",
                Kind::Flag,
            ),
            ("СпособОценкиМПЗ", "Спосіб оцінки запасів", Kind::Ref),
            (
                "СпособОценкиТоваровВРознице",
                "Оцінка товарів у роздробі",
                Kind::Ref,
            ),
            (
                "ИспользуемыеКлассыСчетовРасходов",
                "Класи рахунків витрат",
                Kind::Ref,
            ),
            (
                "СпособРасчетаСебестоимостиПроизводства",
                "Розрахунок собівартості виробництва",
                Kind::Ref,
            ),
        ],
    },
    Def {
        key: "vat",
        title: "Ставки ПДВ",
        source: Source::Own {
            per_organization: false,
        },
        fields: &[
            ("main", "Основна ставка, %", Kind::Percent),
            ("reduced", "Знижена ставка 7, %", Kind::Percent),
            ("agro", "Знижена ставка 14, %", Kind::Percent),
        ],
    },
    Def {
        key: "extra_pay",
        title: "Доплати за нічний, вечірній і надурочний час",
        source: Source::Own {
            per_organization: false,
        },
        fields: &[
            ("night", "Нічні, % ставки (не менше 20)", Kind::Percent),
            ("evening", "Вечірні, % ставки", Kind::Percent),
            (
                "overtime",
                "Надурочні, % ставки (не менше 200)",
                Kind::Percent,
            ),
        ],
    },
    Def {
        key: "profit",
        title: "Податок на прибуток",
        source: Source::Register {
            name: "СтавкиНалогаНаПрибыль",
            series: &["Организация", "ВидНалоговойДеятельности"],
        },
        fields: &[("Ставка", "Ставка, %", Kind::Percent)],
    },
    Def {
        key: "pit",
        title: "ПДФО та військовий збір",
        source: Source::Register {
            name: "СтавкиНДФЛ",
            series: &["ВидСтавки"],
        },
        fields: &[
            ("Ставка", "Ставка, %", Kind::Share),
            ("Порог", "Поріг", Kind::Money),
        ],
    },
    Def {
        key: "esv",
        title: "Ставки внесків і податків на фонд оплати",
        source: Source::Register {
            name: "ШкалаСтавокНалогов",
            series: &["Налог", "НомерПорога", "Организация"],
        },
        fields: &[
            ("Ставка", "Ставка, %", Kind::Share),
            ("Порог", "Поріг", Kind::Money),
        ],
    },
    Def {
        key: "limits",
        title: "Межі бази ЄСВ",
        source: Source::Register {
            name: "ПределыСтраховыхВзносов",
            series: &["ВидЕСВ"],
        },
        fields: &[
            ("Предел", "Максимальна база", Kind::Money),
            ("МинимальнаяБаза", "Мінімальна база", Kind::Money),
        ],
    },
    Def {
        key: "minwage",
        title: "Мінімальна зарплата",
        source: Source::Register {
            name: "МинимальнаяОплатаТруда",
            series: &[],
        },
        fields: &[("Размер", "Розмір", Kind::Money)],
    },
    Def {
        key: "living",
        title: "Прожитковий мінімум",
        source: Source::Register {
            name: "ПрожиточныеМинимумы",
            series: &["СоциальнаяГруппа"],
        },
        fields: &[("Размер", "Розмір", Kind::Money)],
    },
    Def {
        key: "martial",
        title: "Воєнний стан: свята — робочі дні",
        source: Source::Martial,
        fields: &[("to", "Припинено з (порожньо — триває)", Kind::Date)],
    },
];

#[derive(Debug, Serialize)]
pub struct PolicyField {
    pub key: String,
    pub title: String,
    /// text, flag, money, percent, ref, date.
    pub kind: &'static str,
    /// Довідник, з якого вибирати; порожньо — зі списку `choices`.
    pub catalog: String,
    pub choices: Vec<Choice>,
}

/// Один запис ряду: значення, чинні з `since` по `till` (порожньо — донині).
#[derive(Debug, Serialize)]
pub struct PolicyRow {
    /// Порожньо — значення без дати (з довідника або типові); їх не правлять.
    pub since: String,
    pub till: String,
    pub shown: Vec<String>,
    /// Те саме у вигляді, придатному для правки.
    pub values: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct Policy {
    pub key: String,
    pub title: String,
    pub series: Vec<Choice>,
    pub selected: String,
    pub fields: Vec<PolicyField>,
    /// Найновіші перші.
    pub rows: Vec<PolicyRow>,
}

#[derive(Debug, Serialize)]
pub struct PolicySection {
    pub key: String,
    pub title: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PolicyChange {
    pub section: String,
    pub series: String,
    /// Дата запису, який правиться; порожньо — новий запис.
    pub was: String,
    pub since: String,
    pub values: Vec<String>,
}

/// Запис журналу змін регістрів 1С: за ним зміну повторюють у наново завантаженій базі.
#[derive(Debug, Serialize, Deserialize)]
struct Logged {
    change: PolicyChange,
    /// Значення запису до зміни; немає — запис новий.
    before: Option<Vec<String>>,
    delete: bool,
}

pub(crate) enum Replayed {
    Done,
    /// Таке значення вже є.
    Present,
    Conflict(String),
}

fn values_at(p: &Policy, since: &str) -> Option<Vec<String>> {
    p.rows
        .iter()
        .find(|r| !since.is_empty() && r.since == since)
        .map(|r| r.values.clone())
}

fn log(
    c: &Connection,
    change: PolicyChange,
    before: Option<Vec<String>>,
    delete: bool,
) -> Result<()> {
    let entry = serde_json::to_string(&Logged {
        change,
        before,
        delete,
    })
    .map_err(|e| Error(e.to_string()))?;
    c.execute("INSERT INTO policy_log (entry) VALUES (?1)", [entry])?;
    Ok(())
}

/// Повторює записану зміну, якщо дані тут такі самі, якими були перед нею.
pub(crate) fn replay(c: &Connection, entry: &str) -> Result<Replayed> {
    let logged: Logged = serde_json::from_str(entry).map_err(|e| Error(e.to_string()))?;
    let change = &logged.change;
    let title = def(&change.section)?.title;
    let conflict = || Replayed::Conflict(format!("{title}, {}", date_ua(&change.since)));
    let Ok(current) = policy(c, &change.section, &change.series) else {
        return Ok(conflict());
    };
    if current.selected != change.series {
        return Ok(conflict());
    }
    let target = values_at(&current, &change.since);
    let done = if logged.delete {
        match target {
            None => return Ok(Replayed::Present),
            Some(v) if Some(&v) == logged.before.as_ref() => {
                policy_delete(c, &change.section, &change.series, &change.since)
            }
            Some(_) => return Ok(conflict()),
        }
    } else {
        if target.as_ref() == Some(&change.values) {
            return Ok(Replayed::Present);
        }
        let expected = if change.was.is_empty() {
            target.is_none()
        } else {
            values_at(&current, &change.was) == logged.before
                && (change.was == change.since || target.is_none())
        };
        if !expected {
            return Ok(conflict());
        }
        policy_save(c, change)
    };
    Ok(match done {
        Ok(()) => Replayed::Done,
        Err(_) => conflict(),
    })
}

/// Значення, чинне на дату документа.
#[derive(Debug, Serialize)]
pub struct Applied {
    pub title: String,
    pub series: String,
    pub value: String,
    pub since: String,
    pub till: String,
}

fn def(key: &str) -> Result<&'static Def> {
    SECTIONS
        .iter()
        .find(|d| d.key == key)
        .ok_or_else(|| Error("Немає такого розділу облікової політики.".into()))
}

/// Розділи, для яких у цій базі є де зберігати.
pub fn policy_sections(c: &Connection) -> Result<Vec<PolicySection>> {
    let mut out = Vec::new();
    for d in SECTIONS {
        let present = match d.source {
            Source::Register { name, .. } => meta::table(c, name, None)?.is_some(),
            _ => true,
        };
        if present {
            out.push(PolicySection {
                key: d.key.into(),
                title: d.title.into(),
            });
        }
    }
    Ok(out)
}

/// День до `date` (`РРРР-ММ-ДД`).
fn day_before(c: &Connection, date: &str) -> Result<String> {
    Ok(c.query_row("SELECT date(?1, '-1 day')", [date], |r| {
        r.get::<_, Option<String>>(0)
    })?
    .unwrap_or_default())
}

fn day(text: &str) -> &str {
    text.get(..10).unwrap_or(text)
}

/// Проставляє `till` за датою наступного запису; `rows` — від найдавнішого.
fn close_periods(c: &Connection, rows: &mut [PolicyRow]) -> Result<()> {
    for i in 1..rows.len() {
        let next = rows[i].since.clone();
        rows[i - 1].till = day_before(c, &next)?;
    }
    Ok(())
}

// ---------- ряди з регістрів перенесеної бази ----------

struct Stored {
    rowid: i64,
    record: Record,
}

fn register_rows(c: &Connection, src: &Src) -> Result<Vec<Stored>> {
    let names: Vec<&String> = src.scales.keys().collect();
    let list: Vec<String> = names.iter().map(|n| src.t.sql(n)).collect();
    let mut q = c.prepare(&format!(
        "SELECT rowid, {} FROM t{} ORDER BY {}, rowid",
        list.join(","),
        src.t.id,
        src.t.sql("Period")
    ))?;
    let mut found = q.query([])?;
    let mut out = Vec::new();
    while let Some(r) = found.next()? {
        let mut record = Record::new();
        for (i, name) in names.iter().enumerate() {
            record.insert((*name).clone(), r.get(i + 1)?);
        }
        out.push(Stored {
            rowid: r.get(0)?,
            record,
        });
    }
    Ok(out)
}

fn series_key(record: &Record, series: &[&str]) -> String {
    series
        .iter()
        .map(|name| match record.get(*name) {
            Some(v) => crate::key(v.into()),
            None => "n".into(),
        })
        .collect::<Vec<_>>()
        .join("|")
}

fn series_title(c: &Connection, record: &Record, series: &[&str]) -> Result<String> {
    let mut parts = Vec::new();
    for name in series {
        if let Some(v @ Value::Blob(b)) = record.get(*name) {
            if !crate::salary::empty(v) {
                parts.push(shown(c, oblik_storage::rusqlite::types::ValueRef::Blob(b))?);
            }
        }
    }
    Ok(parts.join(" — "))
}

/// Значення реквізиту у двох виглядах: для показу та для правки.
fn read(
    c: &Connection,
    src: &Src,
    record: &Record,
    name: &str,
    kind: Kind,
) -> Result<(String, String)> {
    let raw = record.get(name).cloned().unwrap_or(Value::Null);
    let scale = src.scales.get(name).copied().unwrap_or(0);
    Ok(match kind {
        Kind::Flag => {
            let on = matches!(raw, Value::Integer(1));
            (
                if on { "так" } else { "ні" }.into(),
                if on { "1" } else { "" }.into(),
            )
        }
        Kind::Money => {
            let v = src.number(record, name, 2);
            (scaled(v, 2), plain(v, 2))
        }
        Kind::Share => {
            // частка 0,0841 → «8,41»
            let digits = scale.saturating_sub(2);
            let v = src.number(record, name, scale.max(2));
            let text = plain(v, digits);
            (text.clone(), text)
        }
        Kind::Percent => {
            let text = plain(src.number(record, name, scale), scale);
            (text.clone(), text)
        }
        Kind::Ref => match &raw {
            Value::Blob(b) if !crate::salary::empty(&raw) => (
                shown(c, oblik_storage::rusqlite::types::ValueRef::Blob(b))?,
                crate::key((&raw).into()),
            ),
            _ => (String::new(), String::new()),
        },
        Kind::Date => {
            let text = match &raw {
                Value::Text(t) if day(t) > "1900" => day(t).to_string(),
                _ => String::new(),
            };
            (date_ua(&text), text)
        }
        Kind::Text => {
            let text = match &raw {
                Value::Text(t) => t.clone(),
                _ => String::new(),
            };
            (text.clone(), text)
        }
    })
}

/// Число без поділу на тисячі та зайвих нулів після коми.
fn plain(value: i64, scale: u32) -> String {
    let text: String = scaled(value, scale)
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    if scale == 0 {
        return text;
    }
    text.trim_end_matches('0').trim_end_matches(',').to_string()
}

/// Введене людиною → значення колонки.
fn write(src: &Src, name: &str, kind: Kind, text: &str) -> Result<Value> {
    let text = text.trim();
    let scale = src.scales.get(name).copied().unwrap_or(0);
    let number = |digits: u32, divide: u32| -> Result<Value> {
        let v = parse_scaled(text, digits)?;
        let unit = 10i64.pow(divide);
        if v % unit != 0 {
            return Err(Error(format!("Забагато знаків після коми: «{text}».")));
        }
        Ok(Value::Integer(v / unit))
    };
    Ok(match kind {
        Kind::Flag => Value::Integer(i64::from(text == "1")),
        Kind::Money => match scale {
            s if s >= 2 => Value::Integer(parse_scaled(text, 2)? * 10i64.pow(s - 2)),
            s => number(2, 2 - s)?,
        },
        // частка = відсотки / 100: беремо стільки знаків, скільки вміщує колонка
        Kind::Share => number(4, 6 - scale.min(6))?,
        Kind::Percent => Value::Integer(parse_scaled(text, scale)?),
        Kind::Ref => crate::salary::value(text)?,
        Kind::Date if text.is_empty() => Value::Null,
        Kind::Date => {
            check_date(text)?;
            Value::Text(format!("{text} 00:00:00"))
        }
        Kind::Text => Value::Text(text.into()),
    })
}

/// Значення для вибору реквізиту-посилання: довідник або те, що вже траплялося.
fn choices(c: &Connection, rows: &[Stored], name: &str) -> Result<(String, Vec<Choice>)> {
    links::ensure(c)?;
    let mut seen: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    for row in rows {
        if let Some(v @ Value::Blob(b)) = row.record.get(name) {
            if !crate::salary::empty(v) {
                seen.insert(crate::key(v.into()), b.clone());
            }
        }
    }
    for id in seen.values() {
        if let Some(table) = links::table_of(c, id)? {
            let catalog: Option<String> = c
                .query_row(
                    "SELECT name FROM src_table WHERE id = ?1 AND kind = 'Довідник'",
                    [table],
                    |r| r.get(0),
                )
                .optional()?;
            if let Some(catalog) = catalog {
                return Ok((catalog, Vec::new()));
            }
        }
    }
    let mut out = Vec::new();
    for (value, id) in seen {
        out.push(Choice {
            title: crate::presentation(c, &id)?,
            value,
        });
    }
    out.sort_by(|a, b| a.title.cmp(&b.title));
    Ok((String::new(), out))
}

fn register(
    c: &Connection,
    d: &Def,
    name: &str,
    series: &[&str],
    selected: &str,
) -> Result<Policy> {
    let src = Src::open(c, name, None)?;
    let rows = register_rows(c, &src)?;
    // реквізити, яких у цій конфігурації немає, не показуються
    let fields: Vec<_> = d
        .fields
        .iter()
        .filter(|f| src.t.column(f.0).is_some())
        .collect();

    let mut found: Vec<Choice> = Vec::new();
    for row in &rows {
        let value = series_key(&row.record, series);
        if !found.iter().any(|f| f.value == value) {
            let title = series_title(c, &row.record, series)?;
            found.push(Choice { value, title });
        }
    }
    found.sort_by(|a, b| a.title.cmp(&b.title));
    let selected = found
        .iter()
        .find(|f| f.value == selected)
        .or_else(|| found.first())
        .map_or_else(String::new, |f| f.value.clone());

    let mut out_rows = Vec::new();
    for row in rows
        .iter()
        .filter(|r| series_key(&r.record, series) == selected)
    {
        let mut shown = Vec::new();
        let mut values = Vec::new();
        for (column, _, kind) in &fields {
            let (s, v) = read(c, &src, &row.record, column, *kind)?;
            shown.push(s);
            values.push(v);
        }
        out_rows.push(PolicyRow {
            since: day(crate::salary::text(&row.record, "Period")).into(),
            till: String::new(),
            shown,
            values,
        });
    }
    close_periods(c, &mut out_rows)?;
    out_rows.reverse();

    let mut out_fields = Vec::new();
    for (column, title, kind) in &fields {
        let (catalog, list) = if *kind == Kind::Ref {
            choices(c, &rows, column)?
        } else {
            (String::new(), Vec::new())
        };
        out_fields.push(PolicyField {
            key: (*column).into(),
            title: (*title).into(),
            kind: kind.code(),
            catalog,
            choices: list,
        });
    }
    Ok(Policy {
        key: d.key.into(),
        title: d.title.into(),
        // єдиний ряд вибирати нема з чого
        series: if series.is_empty() { Vec::new() } else { found },
        selected,
        fields: out_fields,
        rows: out_rows,
    })
}

// ---------- власна історія ----------

fn organizations(c: &Connection) -> Result<Vec<Choice>> {
    let Some(t) = meta::table(c, "Организации", None)? else {
        return Ok(Vec::new());
    };
    let found: Vec<(Vec<u8>, Option<String>)> = c
        .prepare(&format!(
            "SELECT {}, {} FROM t{} ORDER BY 2",
            t.sql("ID"),
            t.sql("Description"),
            t.id
        ))?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<std::result::Result<_, _>>()?;
    Ok(found
        .into_iter()
        .map(|(id, title)| Choice {
            value: crate::key(oblik_storage::rusqlite::types::ValueRef::Blob(&id)),
            title: title.unwrap_or_default(),
        })
        .collect())
}

/// Записи власного ряду: дата → (поле → значення), від найдавнішого.
fn own_history(
    c: &Connection,
    section: &str,
    series: &str,
) -> Result<BTreeMap<String, BTreeMap<String, String>>> {
    let mut out: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    let mut q =
        c.prepare("SELECT since, field, value FROM param WHERE section = ?1 AND series = ?2")?;
    let mut rows = q.query([section, series])?;
    while let Some(r) = rows.next()? {
        out.entry(r.get(0)?)
            .or_default()
            .insert(r.get(1)?, r.get(2)?);
    }
    Ok(out)
}

/// Значення без дати: з картки організації 1С або типові ставки ПДВ.
fn base_values(c: &Connection, d: &Def, series: &str) -> Result<Vec<String>> {
    let mut out = vec![String::new(); d.fields.len()];
    if d.key == "vat" {
        // типові ставки за ПКУ, ст. 193; власник має звірити
        return Ok(vec!["20".into(), "7".into(), "14".into()]);
    }
    if d.key == "extra_pay" {
        // мінімуми КЗпП ст. 106, 108; вечірні законом не вимагаються
        return Ok(vec!["20".into(), "0".into(), "200".into()]);
    }
    if d.key != "org" || series.is_empty() {
        return Ok(out);
    }
    let Some(t) = meta::table(c, "Организации", None)? else {
        return Ok(out);
    };
    let id = unkey(series)?;
    if let Some(row) = t.rows(c, "ID", &id)?.into_iter().next() {
        for (i, column) in [
            (0, "НаименованиеПолное"),
            (1, "Description"),
            (2, "КодПоЕДРПОУ"),
        ] {
            if let Some(Value::Text(v)) = row.get(column) {
                out[i] = v.clone();
            }
        }
    }
    Ok(out)
}

fn own(c: &Connection, d: &Def, per_organization: bool, selected: &str) -> Result<Policy> {
    let series = if per_organization {
        organizations(c)?
    } else {
        Vec::new()
    };
    let selected = series
        .iter()
        .find(|f| f.value == selected)
        .or_else(|| series.first())
        .map_or_else(String::new, |f| f.value.clone());
    let mut rows = Vec::new();
    for (since, fields) in own_history(c, d.key, &selected)? {
        let values: Vec<String> = d
            .fields
            .iter()
            .map(|f| fields.get(f.0).cloned().unwrap_or_default())
            .collect();
        rows.push(PolicyRow {
            since,
            till: String::new(),
            shown: values.clone(),
            values,
        });
    }
    close_periods(c, &mut rows)?;
    let first = rows.first().map(|r| r.since.clone());
    let base = base_values(c, d, &selected)?;
    if base.iter().any(|v| !v.is_empty()) {
        let till = match first {
            Some(next) => day_before(c, &next)?,
            None => String::new(),
        };
        rows.insert(
            0,
            PolicyRow {
                since: String::new(),
                till,
                shown: base.clone(),
                values: base,
            },
        );
    }
    rows.reverse();
    Ok(Policy {
        key: d.key.into(),
        title: d.title.into(),
        series,
        selected,
        fields: d
            .fields
            .iter()
            .map(|(key, title, kind)| PolicyField {
                key: (*key).into(),
                title: (*title).into(),
                kind: kind.code(),
                catalog: String::new(),
                choices: Vec::new(),
            })
            .collect(),
        rows,
    })
}

/// Власне значення поля, чинне на дату; порожнє — не задане.
pub(crate) fn own_value(
    c: &Connection,
    section: &str,
    series: &str,
    field: &str,
    date: &str,
) -> Result<String> {
    Ok(c.query_row(
        "SELECT value FROM param WHERE section = ?1 AND series = ?2 AND field = ?3
             AND since <= ?4 ORDER BY since DESC LIMIT 1",
        [section, series, field, day(date)],
        |r| r.get(0),
    )
    .optional()?
    .unwrap_or_default())
}

// ---------- воєнний стан ----------

fn martial(c: &Connection, d: &Def) -> Result<Policy> {
    let martial = crate::salary::martial(c)?;
    let rows = if martial.from.is_empty() {
        Vec::new()
    } else {
        vec![PolicyRow {
            since: martial.from.clone(),
            till: if martial.to.is_empty() {
                String::new()
            } else {
                martial.to.clone()
            },
            shown: vec![date_ua(&martial.to)],
            values: vec![martial.to],
        }]
    };
    Ok(Policy {
        key: d.key.into(),
        title: d.title.into(),
        series: Vec::new(),
        selected: String::new(),
        fields: d
            .fields
            .iter()
            .map(|(key, title, kind)| PolicyField {
                key: (*key).into(),
                title: (*title).into(),
                kind: kind.code(),
                catalog: String::new(),
                choices: Vec::new(),
            })
            .collect(),
        rows,
    })
}

fn set_setting(c: &Connection, name: &str, value: &str) -> Result<()> {
    c.execute(
        "INSERT OR REPLACE INTO settings (key, value) VALUES (?1, ?2)",
        [name, value],
    )?;
    Ok(())
}

// ---------- показ і зміна ----------

/// Розділ облікової політики з історією вибраного ряду.
pub fn policy(c: &Connection, section: &str, series: &str) -> Result<Policy> {
    let d = def(section)?;
    match d.source {
        Source::Register { name, series: dims } => register(c, d, name, dims, series),
        Source::Own { per_organization } => own(c, d, per_organization, series),
        Source::Martial => martial(c, d),
    }
}

/// Дата, яка вже закрита для змін, не може отримати нового чи іншого значення.
fn check_open(c: &Connection, date: &str) -> Result<()> {
    let lock = input::lock(c)?;
    if !date.is_empty() && !lock.is_empty() && date <= lock.as_str() {
        return Err(Error(format!(
            "Період по {} закритий для змін.",
            date_ua(&lock)
        )));
    }
    Ok(())
}

fn taken(since: &str) -> Error {
    Error(format!("Запис із датою {} уже є.", date_ua(since)))
}

fn missing() -> Error {
    Error("Запису з такою датою немає.".into())
}

/// Додає запис «діє з» або виправляє наявний. Інші записи не змінюються.
pub fn policy_save(c: &Connection, change: &PolicyChange) -> Result<()> {
    let d = def(&change.section)?;
    check_date(&change.since)?;
    check_open(c, &change.since)?;
    check_open(c, &change.was)?;
    let current = policy(c, &change.section, &change.series)?;
    if change.values.len() != current.fields.len() {
        return Err(Error(
            "Склад полів змінився: відкрийте розділ знову.".into(),
        ));
    }
    if !change.series.is_empty() && change.series != current.selected {
        return Err(missing());
    }
    let tx = c.unchecked_transaction()?;
    match d.source {
        Source::Register { name, series } => {
            let src = Src::open(&tx, name, None)?;
            let mine: Vec<Stored> = register_rows(&tx, &src)?
                .into_iter()
                .filter(|r| series_key(&r.record, series) == current.selected)
                .collect();
            let at = |date: &str| {
                mine.iter()
                    .find(|r| day(crate::salary::text(&r.record, "Period")) == date)
                    .map(|r| r.rowid)
            };
            if change.since != change.was && at(&change.since).is_some() {
                return Err(taken(&change.since));
            }
            let rowid = if change.was.is_empty() {
                // решта реквізитів переходить із попереднього запису
                let from = mine
                    .iter()
                    .rev()
                    .find(|r| {
                        day(crate::salary::text(&r.record, "Period")) <= change.since.as_str()
                    })
                    .or_else(|| mine.first())
                    .ok_or_else(missing)?;
                let columns: Vec<String> = src.scales.keys().map(|n| src.t.sql(n)).collect();
                let columns = columns.join(",");
                tx.execute(
                    &format!(
                        "INSERT INTO t{0} ({columns}) SELECT {columns} FROM t{0} WHERE rowid = ?1",
                        src.t.id
                    ),
                    [from.rowid],
                )?;
                tx.last_insert_rowid()
            } else {
                at(&change.was).ok_or_else(missing)?
            };
            let mut columns = vec![format!("{} = ?", src.t.sql("Period"))];
            let mut params = vec![Value::Text(format!("{} 00:00:00", change.since))];
            for (field, text) in current.fields.iter().zip(&change.values) {
                let kind = d
                    .fields
                    .iter()
                    .find(|f| f.0 == field.key)
                    .map_or(Kind::Text, |f| f.2);
                columns.push(format!("{} = ?", src.t.sql(&field.key)));
                params.push(write(&src, &field.key, kind, text)?);
            }
            params.push(Value::Integer(rowid));
            tx.execute(
                &format!(
                    "UPDATE t{} SET {} WHERE rowid = ?",
                    src.t.id,
                    columns.join(", ")
                ),
                params_from_iter(params),
            )?;
            count(&tx, src.t.id)?;
            let before = values_at(&current, &change.was);
            let change = PolicyChange {
                series: current.selected.clone(),
                ..change.clone()
            };
            log(&tx, change, before, false)?;
        }
        Source::Own { .. } => {
            let history = own_history(&tx, d.key, &current.selected)?;
            if change.since != change.was && history.contains_key(&change.since) {
                return Err(taken(&change.since));
            }
            if !change.was.is_empty() {
                if !history.contains_key(&change.was) {
                    return Err(missing());
                }
                tx.execute(
                    "DELETE FROM param WHERE section = ?1 AND series = ?2 AND since = ?3",
                    [d.key, &current.selected, &change.was],
                )?;
            }
            for ((key, _, kind), text) in d.fields.iter().zip(&change.values) {
                let mut text = text.trim().to_string();
                if *kind == Kind::Percent && !text.is_empty() {
                    text = plain(parse_scaled(&text, 2)?, 2);
                }
                tx.execute(
                    "INSERT INTO param (section, series, since, field, value)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    [d.key, &current.selected, &change.since, key, &text],
                )?;
            }
        }
        Source::Martial => {
            let to = change.values[0].trim();
            if !to.is_empty() {
                check_date(to)?;
                if to <= change.since.as_str() {
                    return Err(Error("Кінець строку має бути пізніше за початок.".into()));
                }
            }
            set_setting(&tx, "martial_from", &change.since)?;
            set_setting(&tx, "martial_to", to)?;
        }
    }
    tx.commit()?;
    Ok(())
}

fn count(c: &Connection, table: i64) -> Result<()> {
    c.execute(
        &format!("UPDATE src_table SET rows = (SELECT count(*) FROM t{table}) WHERE id = {table}"),
        [],
    )?;
    Ok(())
}

/// Вилучає запис ряду. Єдиний запис регістру не вилучається: з ним зник би сам ряд.
pub fn policy_delete(c: &Connection, section: &str, series: &str, since: &str) -> Result<()> {
    let d = def(section)?;
    check_date(since)?;
    check_open(c, since)?;
    let current = policy(c, section, series)?;
    if !series.is_empty() && series != current.selected {
        return Err(missing());
    }
    if !current.rows.iter().any(|r| r.since == since) {
        return Err(missing());
    }
    let tx = c.unchecked_transaction()?;
    match d.source {
        Source::Register { name, series } => {
            if current.rows.len() == 1 {
                return Err(Error(
                    "Це єдиний запис: його можна змінити, а не вилучити.".into(),
                ));
            }
            let src = Src::open(&tx, name, None)?;
            let rows = register_rows(&tx, &src)?;
            for row in rows.iter().filter(|r| {
                series_key(&r.record, series) == current.selected
                    && day(crate::salary::text(&r.record, "Period")) == since
            }) {
                tx.execute(
                    &format!("DELETE FROM t{} WHERE rowid = ?1", src.t.id),
                    [row.rowid],
                )?;
            }
            count(&tx, src.t.id)?;
            let change = PolicyChange {
                section: section.into(),
                series: current.selected.clone(),
                was: String::new(),
                since: since.into(),
                values: Vec::new(),
            };
            log(&tx, change, values_at(&current, since), true)?;
        }
        Source::Own { .. } => {
            tx.execute(
                "DELETE FROM param WHERE section = ?1 AND series = ?2 AND since = ?3",
                [d.key, &current.selected, since],
            )?;
        }
        Source::Martial => {
            set_setting(&tx, "martial_from", "")?;
            set_setting(&tx, "martial_to", "")?;
        }
    }
    tx.commit()?;
    Ok(())
}

/// Що чинне на дату документа: ставки та межі, за якими він рахується.
pub fn policy_applied(c: &Connection, date: &str) -> Result<Vec<Applied>> {
    check_date(date)?;
    let mut out = Vec::new();
    for section in ["pit", "minwage", "living", "limits"] {
        let d = def(section)?;
        let Source::Register { name, .. } = d.source else {
            continue;
        };
        if meta::table(c, name, None)?.is_none() {
            continue;
        }
        let first = policy(c, section, "")?;
        let mut series: Vec<Choice> = first.series;
        if series.is_empty() {
            series.push(Choice {
                value: String::new(),
                title: String::new(),
            });
        }
        for s in series {
            let found = policy(c, section, &s.value)?;
            let Some(row) = found.rows.iter().find(|r| r.since.as_str() <= date) else {
                continue;
            };
            // перший реквізит — сама ставка чи розмір; порожні ряди не заважають
            let value = row.shown.first().cloned().unwrap_or_default();
            if value.is_empty() || value == "0" {
                continue;
            }
            out.push(Applied {
                title: d.title.into(),
                series: s.title,
                value: if found.fields[0].kind == "percent" {
                    format!("{value} %")
                } else {
                    value
                },
                since: row.since.clone(),
                till: row.till.clone(),
            });
        }
    }
    Ok(out)
}

/// Ряд власної історії для організації.
pub(crate) fn series_of(id: &[u8]) -> String {
    crate::key(oblik_storage::rusqlite::types::ValueRef::Blob(id))
}
