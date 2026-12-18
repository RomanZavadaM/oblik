//! Універсальна форма введення: будь-який вид документа описується даними (поля шапки й
//! табличні частини з типами), а порожній запис і перевірка значень будуються з опису.
//! Опис береться з конфігурації бази; тут лише логіка, без доступу до бази.
use oblik_storage::rusqlite::{Connection, OptionalExtension};
use oblik_storage::{Error, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

/// Тип поля.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum FieldType {
    Number {
        len: Option<u32>,
        prec: Option<u32>,
        non_negative: bool,
    },
    Text {
        len: Option<u32>,
    },
    Bool,
    Date,
    /// Посилання на об'єкт за його ідентифікатором у конфігурації.
    Ref {
        target: String,
    },
    /// Кілька дозволених типів; значення посилань — `{"target": …, "id": …}`.
    Composite {
        options: Vec<FieldType>,
    },
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FieldSpec {
    pub name: String,
    pub title: String,
    #[serde(flatten)]
    pub ty: FieldType,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PartSpec {
    pub name: String,
    pub title: String,
    pub fields: Vec<FieldSpec>,
}

/// Опис виду документа.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DocSpec {
    pub name: String,
    pub title: String,
    pub fields: Vec<FieldSpec>,
    pub parts: Vec<PartSpec>,
}

/// Введені значення: шапка й рядки табличних частин.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub fields: Map<String, Value>,
    pub parts: BTreeMap<String, Vec<Map<String, Value>>>,
}

/// Зауваження до введеного значення; `path` — `Поле` або `Частина[2].Поле`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Problem {
    pub path: String,
    pub message: String,
}

/// Порожній запис: усі поля шапки незаповнені, табличні частини без рядків.
pub fn blank(spec: &DocSpec) -> Entry {
    Entry {
        fields: spec
            .fields
            .iter()
            .map(|f| (f.name.clone(), Value::Null))
            .collect(),
        parts: spec
            .parts
            .iter()
            .map(|p| (p.name.clone(), Vec::new()))
            .collect(),
    }
}

/// Порожній рядок табличної частини.
pub fn blank_row(part: &PartSpec) -> Map<String, Value> {
    part.fields
        .iter()
        .map(|f| (f.name.clone(), Value::Null))
        .collect()
}

/// Перевіряє запис за описом. Порожні значення дозволені: обов'язковість визначає проведення.
pub fn check(spec: &DocSpec, entry: &Entry) -> Vec<Problem> {
    let mut out = Vec::new();
    check_map(&spec.fields, &entry.fields, "", &mut out);
    for (name, rows) in &entry.parts {
        let Some(part) = spec.parts.iter().find(|p| &p.name == name) else {
            out.push(problem(name, "у документі немає такої табличної частини"));
            continue;
        };
        for (i, row) in rows.iter().enumerate() {
            let prefix = format!("{name}[{}].", i + 1);
            check_map(&part.fields, row, &prefix, &mut out);
        }
    }
    out
}

fn problem(path: &str, message: &str) -> Problem {
    Problem {
        path: path.to_string(),
        message: message.to_string(),
    }
}

fn check_map(
    fields: &[FieldSpec],
    values: &Map<String, Value>,
    prefix: &str,
    out: &mut Vec<Problem>,
) {
    for (name, value) in values {
        let path = format!("{prefix}{name}");
        match fields.iter().find(|f| &f.name == name) {
            None => out.push(problem(&path, "такого поля немає")),
            Some(f) => {
                if let Some(message) = check_value(&f.ty, value) {
                    out.push(problem(&path, &message));
                }
            }
        }
    }
}

fn check_value(ty: &FieldType, value: &Value) -> Option<String> {
    if value.is_null() || value.as_str() == Some("") {
        return None;
    }
    match ty {
        FieldType::Number {
            len,
            prec,
            non_negative,
        } => check_number(value, *len, *prec, *non_negative),
        FieldType::Text { len } => {
            let Some(text) = value.as_str() else {
                return Some("очікується текст".to_string());
            };
            match len {
                Some(l) if *l > 0 && text.chars().count() > *l as usize => {
                    Some(format!("текст довший за {l} знаків"))
                }
                _ => None,
            }
        }
        FieldType::Bool => (!value.is_boolean()).then(|| "очікується так або ні".to_string()),
        FieldType::Date => match value.as_str() {
            Some(text) if is_date(text) => None,
            _ => Some("очікується дата РРРР-ММ-ДД".to_string()),
        },
        FieldType::Ref { .. } => match value.as_str() {
            Some(id) if is_id(id) => None,
            _ => Some("очікується ідентифікатор (шістнадцяткові цифри)".to_string()),
        },
        FieldType::Composite { options } => check_composite(options, value),
        FieldType::Unknown => None,
    }
}

fn check_composite(options: &[FieldType], value: &Value) -> Option<String> {
    if let Some(obj) = value.as_object() {
        let target = obj.get("target").and_then(Value::as_str).unwrap_or("");
        let id = obj.get("id").and_then(Value::as_str).unwrap_or("");
        let allowed = options
            .iter()
            .any(|o| matches!(o, FieldType::Ref { target: t } if t == target));
        if !allowed {
            return Some("тип посилання не дозволений для цього поля".to_string());
        }
        return (!is_id(id)).then(|| "очікується ідентифікатор (шістнадцяткові цифри)".to_string());
    }
    let plain: Vec<&FieldType> = options
        .iter()
        .filter(|o| !matches!(o, FieldType::Ref { .. }))
        .collect();
    if plain.iter().any(|o| check_value(o, value).is_none()) {
        None
    } else {
        Some("значення не підходить до жодного з дозволених типів".to_string())
    }
}

fn check_number(
    value: &Value,
    len: Option<u32>,
    prec: Option<u32>,
    non_negative: bool,
) -> Option<String> {
    let text = match value {
        Value::Number(n) => n.to_string(),
        Value::String(s) => s.trim().to_string(),
        _ => return Some("очікується число".to_string()),
    };
    let digits = text.strip_prefix(['-', '+']).unwrap_or(&text);
    let (int, frac) = digits.split_once('.').unwrap_or((digits, ""));
    let numeric = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    if !numeric(int) || !numeric(frac) || (int.is_empty() && frac.is_empty()) {
        return Some("очікується число".to_string());
    }
    if non_negative && text.starts_with('-') && digits.bytes().any(|b| b != b'0' && b != b'.') {
        return Some("число не може бути від'ємним".to_string());
    }
    let scale = prec.unwrap_or(0) as usize;
    if frac.trim_end_matches('0').len() > scale {
        return Some(format!("більше {scale} знаків після коми"));
    }
    if let Some(l) = len {
        let room = (l as usize).saturating_sub(scale);
        if int.trim_start_matches('0').len() > room {
            return Some(format!("забагато цифр: ціла частина до {room} знаків"));
        }
    }
    None
}

fn is_date(text: &str) -> bool {
    let b = text.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' || !text.is_ascii() {
        return false;
    }
    let part = |range: std::ops::Range<usize>| text[range].parse::<u32>().ok();
    let (Some(y), Some(m), Some(d)) = (part(0..4), part(5..7), part(8..10)) else {
        return false;
    };
    let leap = (y.is_multiple_of(4) && !y.is_multiple_of(100)) || y.is_multiple_of(400);
    let days = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    y >= 1 && (1..=days).contains(&d)
}

fn is_id(text: &str) -> bool {
    !text.is_empty() && text.len().is_multiple_of(2) && text.bytes().all(|b| b.is_ascii_hexdigit())
}

// ---------- чернетки ----------

/// Введені документи зберігаються окремо від проведеного обліку: у таблиці чернеток.
/// Вони не потрапляють у звіти й у файл 1С, доки не з'являться правила проведення виду.
const DRAFTS: &str = "CREATE TABLE IF NOT EXISTS generic_doc (
    id TEXT PRIMARY KEY, kind TEXT NOT NULL, entry TEXT NOT NULL, saved TEXT NOT NULL
) WITHOUT ROWID";

/// Збережений запис.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Draft {
    pub id: String,
    pub kind: String,
    pub entry: Entry,
    pub saved: String,
}

/// Рядок переліку чернеток.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DraftInfo {
    pub id: String,
    pub kind: String,
    pub saved: String,
}

fn json_error(e: serde_json::Error) -> Error {
    Error(e.to_string())
}

/// Зберігає запис. Порожній `id` створює нову чернетку й повертає її ідентифікатор; непорожній
/// переписує наявну того самого виду. Запис із зауваженнями не зберігається.
pub fn save_draft(c: &Connection, spec: &DocSpec, entry: &Entry, id: &str) -> Result<String> {
    let problems = check(spec, entry);
    if let Some(first) = problems.first() {
        return Err(Error(format!(
            "{}: {} (усього зауважень: {})",
            first.path,
            first.message,
            problems.len()
        )));
    }
    c.execute_batch(DRAFTS)?;
    let json = serde_json::to_string(entry).map_err(json_error)?;
    if id.is_empty() {
        let new: String = c.query_row("SELECT lower(hex(randomblob(16)))", [], |r| r.get(0))?;
        c.execute(
            "INSERT INTO generic_doc (id, kind, entry, saved) VALUES (?1, ?2, ?3, datetime('now'))",
            (&new, &spec.name, &json),
        )?;
        return Ok(new);
    }
    let changed = c.execute(
        "UPDATE generic_doc SET entry = ?1, saved = datetime('now') WHERE id = ?2 AND kind = ?3",
        (&json, id, &spec.name),
    )?;
    if changed == 0 {
        return Err(Error("Такої чернетки цього виду немає.".into()));
    }
    Ok(id.to_string())
}

/// Читає збережений запис.
pub fn load_draft(c: &Connection, id: &str) -> Result<Option<Draft>> {
    c.execute_batch(DRAFTS)?;
    let row = c
        .query_row(
            "SELECT kind, entry, saved FROM generic_doc WHERE id = ?1",
            [id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            },
        )
        .optional()?;
    row.map(|(kind, entry, saved)| -> Result<Draft> {
        Ok(Draft {
            id: id.to_string(),
            kind,
            entry: serde_json::from_str(&entry).map_err(json_error)?,
            saved,
        })
    })
    .transpose()
}

/// Перелік чернеток; порожній `kind` — усіх видів. Найновіші першими.
pub fn list_drafts(c: &Connection, kind: &str) -> Result<Vec<DraftInfo>> {
    c.execute_batch(DRAFTS)?;
    let mut q = c.prepare(
        "SELECT id, kind, saved FROM generic_doc WHERE (?1 = '' OR kind = ?1)
         ORDER BY saved DESC, id",
    )?;
    let rows = q
        .query_map([kind], |r| {
            Ok(DraftInfo {
                id: r.get(0)?,
                kind: r.get(1)?,
                saved: r.get(2)?,
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// Вилучає чернетку; `true`, якщо вона була.
pub fn delete_draft(c: &Connection, id: &str) -> Result<bool> {
    c.execute_batch(DRAFTS)?;
    Ok(c.execute("DELETE FROM generic_doc WHERE id = ?1", [id])? > 0)
}

/// Описи всіх видів документів, збережені під час імпорту; за назвою.
pub fn doc_specs(c: &Connection) -> Result<Vec<DocSpec>> {
    let mut q = c.prepare("SELECT spec FROM doc_spec ORDER BY title, name")?;
    let texts = q
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    texts
        .iter()
        .map(|t| serde_json::from_str(t).map_err(json_error))
        .collect()
}

/// Опис одного виду.
pub fn doc_spec(c: &Connection, name: &str) -> Result<Option<DocSpec>> {
    let text: Option<String> = c
        .query_row("SELECT spec FROM doc_spec WHERE name = ?1", [name], |r| {
            r.get(0)
        })
        .optional()?;
    text.map(|t| serde_json::from_str(&t).map_err(json_error))
        .transpose()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn field(name: &str, ty: FieldType) -> FieldSpec {
        FieldSpec {
            name: name.into(),
            title: name.into(),
            ty,
        }
    }

    fn spec() -> DocSpec {
        DocSpec {
            name: "Тест".into(),
            title: "Тест".into(),
            fields: vec![
                field(
                    "Сума",
                    FieldType::Number {
                        len: Some(10),
                        prec: Some(2),
                        non_negative: true,
                    },
                ),
                field("Коментар", FieldType::Text { len: Some(5) }),
                field("Проведено", FieldType::Bool),
                field("Дата", FieldType::Date),
                field(
                    "Контрагент",
                    FieldType::Ref {
                        target: "aa".into(),
                    },
                ),
                field(
                    "Сторона",
                    FieldType::Composite {
                        options: vec![
                            FieldType::Ref {
                                target: "aa".into(),
                            },
                            FieldType::Ref {
                                target: "bb".into(),
                            },
                            FieldType::Bool,
                        ],
                    },
                ),
            ],
            parts: vec![PartSpec {
                name: "Рядки".into(),
                title: "Рядки".into(),
                fields: vec![field(
                    "Сума",
                    FieldType::Number {
                        len: Some(4),
                        prec: Some(0),
                        non_negative: false,
                    },
                )],
            }],
        }
    }

    fn entry(fields: Value) -> Entry {
        Entry {
            fields: fields.as_object().cloned().unwrap_or_default(),
            parts: BTreeMap::new(),
        }
    }

    fn paths(spec: &DocSpec, e: &Entry) -> Vec<String> {
        check(spec, e).into_iter().map(|p| p.path).collect()
    }

    #[test]
    fn blank_entry_is_valid_and_has_every_field() {
        let s = spec();
        let e = blank(&s);
        assert_eq!(e.fields.len(), 6);
        assert!(e.parts["Рядки"].is_empty());
        assert!(check(&s, &e).is_empty());
        assert_eq!(blank_row(&s.parts[0]).len(), 1);
    }

    #[test]
    fn good_values_pass() {
        let e = entry(json!({
            "Сума": "12345678.90", "Коментар": "п'ять", "Проведено": true,
            "Дата": "2024-02-29", "Контрагент": "0a1b",
            "Сторона": {"target": "bb", "id": "ff00"}
        }));
        assert!(check(&spec(), &e).is_empty());
        let plain = entry(json!({"Сторона": false, "Сума": 5}));
        assert!(check(&spec(), &plain).is_empty());
    }

    #[test]
    fn bad_values_are_reported_by_field() {
        let e = entry(json!({
            "Сума": -1, "Коментар": "задовгий", "Проведено": "так",
            "Дата": "2023-02-29", "Контрагент": "xyz", "Сторона": {"target": "cc", "id": "00"},
            "Немає": 1
        }));
        let mut p = paths(&spec(), &e);
        p.sort();
        let mut want = vec![
            "Сума",
            "Коментар",
            "Проведено",
            "Дата",
            "Контрагент",
            "Сторона",
            "Немає",
        ];
        want.sort();
        assert_eq!(p, want);
    }

    #[test]
    fn number_limits_digits_and_scale() {
        let s = spec();
        assert!(paths(&s, &entry(json!({"Сума": "123456789.00"}))).contains(&"Сума".to_string()));
        assert!(paths(&s, &entry(json!({"Сума": "1.234"}))).contains(&"Сума".to_string()));
        assert!(paths(&s, &entry(json!({"Сума": "12345678.9"}))).is_empty());
        assert!(paths(&s, &entry(json!({"Сума": "abc"}))).contains(&"Сума".to_string()));
        assert!(paths(&s, &entry(json!({"Сума": "-0"}))).is_empty());
    }

    #[test]
    fn table_rows_are_checked_with_row_numbers() {
        let s = spec();
        let mut e = blank(&s);
        let good = json!({"Сума": -5}).as_object().cloned().unwrap_or_default();
        let bad = json!({"Сума": 123456})
            .as_object()
            .cloned()
            .unwrap_or_default();
        e.parts.insert("Рядки".into(), vec![good, bad]);
        assert_eq!(paths(&s, &e), ["Рядки[2].Сума"]);
        e.parts.insert("Зайва".into(), Vec::new());
        assert!(paths(&s, &e).contains(&"Зайва".to_string()));
    }

    #[test]
    fn spec_round_trips_through_json() {
        let s = spec();
        let text = serde_json::to_string(&s).unwrap();
        let back: DocSpec = serde_json::from_str(&text).unwrap();
        assert_eq!(back, s);
    }

    fn memory() -> Connection {
        Connection::open_in_memory().unwrap()
    }

    #[test]
    fn drafts_are_saved_loaded_updated_and_deleted() {
        let c = memory();
        let s = spec();
        let mut e = entry(json!({"Сума": "10.5", "Дата": "2026-12-18"}));
        let row = json!({"Сума": 7}).as_object().cloned().unwrap_or_default();
        e.parts.insert("Рядки".into(), vec![row]);
        let id = save_draft(&c, &s, &e, "").unwrap();
        assert_eq!(id.len(), 32);
        let got = load_draft(&c, &id).unwrap().unwrap();
        assert_eq!((got.kind.as_str(), &got.entry), ("Тест", &e));
        let mut e2 = e.clone();
        e2.fields.insert("Сума".into(), json!("11"));
        assert_eq!(save_draft(&c, &s, &e2, &id).unwrap(), id);
        assert_eq!(load_draft(&c, &id).unwrap().unwrap().entry, e2);
        assert_eq!(list_drafts(&c, "").unwrap().len(), 1);
        assert_eq!(list_drafts(&c, "Інший").unwrap().len(), 0);
        assert!(delete_draft(&c, &id).unwrap());
        assert!(!delete_draft(&c, &id).unwrap());
        assert!(load_draft(&c, &id).unwrap().is_none());
    }

    #[test]
    fn invalid_or_foreign_drafts_are_refused() {
        let c = memory();
        let s = spec();
        let bad = entry(json!({"Дата": "2026-13-01"}));
        let err = save_draft(&c, &s, &bad, "").unwrap_err();
        assert!(err.0.contains("Дата"));
        assert!(list_drafts(&c, "").unwrap().is_empty());
        let ok = entry(json!({"Сума": 1}));
        assert!(save_draft(&c, &s, &ok, "00ff").is_err());
        let id = save_draft(&c, &s, &ok, "").unwrap();
        let mut other = s.clone();
        other.name = "Інший".into();
        assert!(save_draft(&c, &other, &ok, &id).is_err());
    }

    #[test]
    fn specs_stored_by_the_import_are_read_back() {
        let c = memory();
        c.execute_batch("CREATE TABLE doc_spec (name TEXT PRIMARY KEY, title TEXT, spec TEXT)")
            .unwrap();
        let text = r#"{"name":"Вид","title":"Назва","fields":[
            {"name":"Сума","title":"Сума","type":"number","len":15,"prec":2,"non_negative":false},
            {"name":"Тип","title":"Тип","type":"composite","options":[
                {"type":"ref","target":"Контрагенты"},{"type":"bool"}]},
            {"name":"Х","title":"Х","type":"unknown"}],
            "parts":[{"name":"Рядки","title":"Рядки","fields":[
                {"name":"Дата","title":"Дата","type":"date"},
                {"name":"Рядок","title":"Рядок","type":"text","len":null}]}]}"#;
        c.execute("INSERT INTO doc_spec VALUES ('Вид', 'Назва', ?1)", [text])
            .unwrap();
        let all = doc_specs(&c).unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].fields.len(), 3);
        assert_eq!(all[0].parts[0].fields[1].ty, FieldType::Text { len: None });
        assert_eq!(doc_spec(&c, "Вид").unwrap().unwrap(), all[0]);
        assert!(doc_spec(&c, "Немає").unwrap().is_none());
    }
}
