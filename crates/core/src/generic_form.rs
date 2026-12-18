//! Універсальна форма введення: будь-який вид документа описується даними (поля шапки й
//! табличні частини з типами), а порожній запис і перевірка значень будуються з опису.
//! Опис береться з конфігурації бази; тут лише логіка, без доступу до бази.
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
}
