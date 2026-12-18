//! Опис видів документів з конфігурації: реквізити шапки, табличні частини й типи полів.
//! Читається те, що лежить у самій базі, тому форма введення будується з опису, а не з коду.
use crate::config::{header, parse, Metadata, Tree};
use oblik_storage::rusqlite::Connection;
use oblik_storage::Result;
use serde_json::{json, Value};
use std::collections::HashMap;

/// Клас списку реквізитів документа.
const HEADER_ATTRS: &str = "45e46cbc-3e24-4165-8b7b-cc98a6f80211";
/// Клас списку табличних частин.
const TABLE_PARTS: &str = "21c53e09-8950-4b5e-a6a0-1054f1bbc274";
/// Клас списку реквізитів табличної частини.
const PART_FIELDS: &str = "888744e1-b616-11d4-9436-004095e12fc7";

/// Вид значення поля.
#[derive(Debug, Clone, PartialEq)]
pub enum DocFieldKind {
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
    /// Посилання на об'єкт конфігурації (довідник, перелік, документ, план) за його uuid.
    Ref(String),
    /// Кілька дозволених типів.
    Composite(Vec<DocFieldKind>),
    Unknown,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DocField {
    pub uuid: String,
    pub name: String,
    pub title: String,
    pub kind: DocFieldKind,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DocPart {
    pub uuid: String,
    pub name: String,
    pub title: String,
    pub fields: Vec<DocField>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DocKind {
    pub uuid: String,
    pub name: String,
    pub title: String,
    pub fields: Vec<DocField>,
    pub parts: Vec<DocPart>,
}

/// Елементи списку класу `{uuid класу,кількість,елементи…}`.
fn class_items<'a>(n: &'a Tree, class: &str) -> Option<&'a [Tree]> {
    let l = n.list();
    let count: usize = l.get(1)?.atom()?.parse().ok()?;
    (l.first()?.atom()? == class && count + 2 == l.len()).then(|| &l[2..])
}

fn find_class<'a>(n: &'a Tree, class: &str, out: &mut Vec<&'a [Tree]>) {
    if let Some(items) = class_items(n, class) {
        out.push(items);
        return;
    }
    for child in n.list() {
        find_class(child, class, out);
    }
}

/// Перший заголовок об'єкта всередині елемента: (uuid, ім'я, назва).
fn first_header(n: &Tree) -> Option<(String, String, String)> {
    if let Some((uuid, name)) = header(n) {
        return Some((uuid.to_string(), name.name, name.title));
    }
    n.list().iter().find_map(first_header)
}

fn number(n: Option<&Tree>) -> Option<u32> {
    n.and_then(Tree::atom).and_then(|a| a.parse().ok())
}

fn kind_of(item: &Tree) -> DocFieldKind {
    let l = item.list();
    match l.first().and_then(Tree::quoted) {
        Some("N") => DocFieldKind::Number {
            len: number(l.get(1)),
            prec: number(l.get(2)),
            non_negative: number(l.get(3)) == Some(1),
        },
        Some("S") => DocFieldKind::Text {
            len: number(l.get(1)),
        },
        Some("B") => DocFieldKind::Bool,
        Some("D") => DocFieldKind::Date,
        Some("#") => l
            .get(1)
            .and_then(Tree::atom)
            .map_or(DocFieldKind::Unknown, |u| DocFieldKind::Ref(u.to_string())),
        _ => DocFieldKind::Unknown,
    }
}

/// Поле: вузол `{2,заголовок,{"Pattern",типи…}}` усередині елемента списку реквізитів.
fn find_field(n: &Tree) -> Option<DocField> {
    let l = n.list();
    if l.len() >= 3 {
        let pattern = l[2].list();
        if pattern.first().and_then(Tree::quoted) == Some("Pattern") {
            if let Some((uuid, name)) = header(&l[1]) {
                let mut kinds: Vec<DocFieldKind> = pattern[1..].iter().map(kind_of).collect();
                let kind = match kinds.len() {
                    0 => DocFieldKind::Unknown,
                    1 => kinds.remove(0),
                    _ => DocFieldKind::Composite(kinds),
                };
                return Some(DocField {
                    uuid: uuid.to_string(),
                    name: name.name,
                    title: name.title,
                    kind,
                });
            }
        }
    }
    l.iter().find_map(find_field)
}

fn fields_of(items: &[Tree]) -> Vec<DocField> {
    items.iter().filter_map(find_field).collect()
}

fn kind_from(uuid: &str, tree: &Tree) -> Option<DocKind> {
    let (_, name, title) = first_header(tree)?;
    let mut attrs = Vec::new();
    find_class(tree, HEADER_ATTRS, &mut attrs);
    let fields = attrs.into_iter().flat_map(fields_of).collect();
    let mut part_lists = Vec::new();
    find_class(tree, TABLE_PARTS, &mut part_lists);
    let mut parts = Vec::new();
    for item in part_lists.into_iter().flatten() {
        let Some((part_uuid, part_name, part_title)) = first_header(item) else {
            continue;
        };
        let mut lists = Vec::new();
        find_class(item, PART_FIELDS, &mut lists);
        parts.push(DocPart {
            uuid: part_uuid,
            name: part_name,
            title: part_title,
            fields: lists.into_iter().flat_map(fields_of).collect(),
        });
    }
    Some(DocKind {
        uuid: uuid.to_string(),
        name,
        title,
        fields,
        parts,
    })
}

/// Описи всіх видів документів: `files` — файли конфігурації з назвою-uuid, `db_names` — файл
/// `DBNames`. Види без читабельного опису пропускаються. Порядок — за ім'ям.
pub fn doc_kinds(files: &HashMap<String, Vec<u8>>, db_names: &[u8]) -> Vec<DocKind> {
    let Some(names) = parse(&String::from_utf8_lossy(db_names)) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for e in names.list().get(1).map(Tree::list).unwrap_or_default() {
        let [uuid, prefix, _] = e.list() else {
            continue;
        };
        let (Some(uuid), Some("Document")) = (uuid.atom(), prefix.quoted()) else {
            continue;
        };
        let Some(text) = files.get(uuid) else {
            continue;
        };
        let Some(tree) = parse(&String::from_utf8_lossy(text)) else {
            continue;
        };
        out.extend(kind_from(uuid, &tree));
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

fn kind_json(kind: &DocFieldKind, meta: &Metadata) -> Value {
    match kind {
        DocFieldKind::Number {
            len,
            prec,
            non_negative,
        } => json!({"type": "number", "len": len, "prec": prec, "non_negative": non_negative}),
        DocFieldKind::Text { len } => json!({"type": "text", "len": len}),
        DocFieldKind::Bool => json!({"type": "bool"}),
        DocFieldKind::Date => json!({"type": "date"}),
        DocFieldKind::Ref(uuid) => {
            let target = meta
                .object_name(uuid)
                .map_or_else(|| uuid.clone(), |n| n.name.clone());
            json!({"type": "ref", "target": target})
        }
        DocFieldKind::Composite(options) => {
            let list: Vec<Value> = options.iter().map(|k| kind_json(k, meta)).collect();
            json!({"type": "composite", "options": list})
        }
        DocFieldKind::Unknown => json!({"type": "unknown"}),
    }
}

fn field_json(f: &DocField, meta: &Metadata) -> Value {
    let mut v = kind_json(&f.kind, meta);
    v["name"] = json!(f.name);
    v["title"] = json!(f.title);
    v
}

/// Опис виду в тому вигляді, який читає форма введення ядра.
fn spec_json(kind: &DocKind, meta: &Metadata) -> Value {
    let fields: Vec<Value> = kind.fields.iter().map(|f| field_json(f, meta)).collect();
    let parts: Vec<Value> = kind
        .parts
        .iter()
        .map(|p| {
            let fields: Vec<Value> = p.fields.iter().map(|f| field_json(f, meta)).collect();
            json!({"name": p.name, "title": p.title, "fields": fields})
        })
        .collect();
    json!({"name": kind.name, "title": kind.title, "fields": fields, "parts": parts})
}

/// Записує описи всіх видів документів у базу, щоб форма введення працювала без конфігурації.
pub(crate) fn store_specs(
    c: &Connection,
    files: &HashMap<String, Vec<u8>>,
    db_names: &[u8],
    meta: &Metadata,
) -> Result<()> {
    let tx = c.unchecked_transaction()?;
    for kind in doc_kinds(files, db_names) {
        tx.execute(
            "INSERT OR REPLACE INTO doc_spec (name, title, spec) VALUES (?1, ?2, ?3)",
            (&kind.name, &kind.title, spec_json(&kind, meta).to_string()),
        )?;
    }
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOC: &str = r##"{1,{39,aa,bb},
      {0,{1,{1,0,doc1},"Взаємозалік",{2,"ru","Взаимозачет","uk","Взаємозалік"},"",0,0}},
      {45e46cbc-3e24-4165-8b7b-cc98a6f80211,5,
        {{5,{27,{2,{1,{1,0,f1},"Сума",{1,"uk","Сума"},"",0,0},{"Pattern",{"N",15,2,1}}},0}}},
        {{5,{27,{2,{1,{1,0,f2},"Коментар",{1,"uk","Коментар"},"",0,0},{"Pattern",{"S",30,1}}},0}}},
        {{5,{27,{2,{1,{1,0,f3},"Проведено",{1,"uk","Проведено"},"",0,0},{"Pattern",{"B"}}},0}}},
        {{5,{27,{2,{1,{1,0,f4},"Дата",{1,"uk","Дата"},"",0,0},{"Pattern",{"D","D"}}},0}}},
        {{5,{27,{2,{1,{1,0,f5},"Сторона",{1,"uk","Сторона"},"",0,0},
          {"Pattern",{"#",cafe},{"#",beef}}},0}}}},
      {21c53e09-8950-4b5e-a6a0-1054f1bbc274,1,
        {{1,{11,xx,{0,{1,{1,0,p1},"Рядки",{1,"uk","Рядки боргу"},"",0,0},0}}},1,
          {888744e1-b616-11d4-9436-004095e12fc7,1,
            {{8,{27,{2,{1,{1,0,f6},"Договір",{1,"uk","Договір"},"",0,0},
              {"Pattern",{"#",d00d}}},0}}}}}}}"##;

    const NAMES: &str = r#"{x,{3,{doc1,"Document",12},{p1,"Document",13},{zz,"Catalog",5}}}"#;

    #[test]
    fn document_kinds_are_read_from_the_config() {
        let files = HashMap::from([
            ("doc1".to_string(), DOC.as_bytes().to_vec()),
            ("zz".to_string(), DOC.as_bytes().to_vec()),
        ]);
        let kinds = doc_kinds(&files, NAMES.as_bytes());
        assert_eq!(kinds.len(), 1);
        let k = &kinds[0];
        assert_eq!(
            (k.name.as_str(), k.title.as_str()),
            ("Взаємозалік", "Взаємозалік")
        );
        let names: Vec<&str> = k.fields.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["Сума", "Коментар", "Проведено", "Дата", "Сторона"]);
        assert_eq!(
            k.fields[0].kind,
            DocFieldKind::Number {
                len: Some(15),
                prec: Some(2),
                non_negative: true
            }
        );
        assert_eq!(k.fields[1].kind, DocFieldKind::Text { len: Some(30) });
        assert_eq!(k.fields[2].kind, DocFieldKind::Bool);
        assert_eq!(k.fields[3].kind, DocFieldKind::Date);
        assert_eq!(
            k.fields[4].kind,
            DocFieldKind::Composite(vec![
                DocFieldKind::Ref("cafe".into()),
                DocFieldKind::Ref("beef".into())
            ])
        );
        assert_eq!(k.parts.len(), 1);
        assert_eq!(k.parts[0].name, "Рядки");
        assert_eq!(k.parts[0].title, "Рядки боргу");
        assert_eq!(k.parts[0].fields.len(), 1);
        assert_eq!(k.parts[0].fields[0].kind, DocFieldKind::Ref("d00d".into()));
    }

    #[test]
    fn unreadable_input_gives_no_kinds() {
        let files = HashMap::from([("doc1".to_string(), b"not a config".to_vec())]);
        assert!(doc_kinds(&files, NAMES.as_bytes()).is_empty());
        assert!(doc_kinds(&files, b"broken").is_empty());
    }

    #[test]
    fn specs_are_stored_in_the_shape_the_form_reads() {
        let files = HashMap::from([("doc1".to_string(), DOC.as_bytes().to_vec())]);
        let meta = Metadata::new(&files, NAMES.as_bytes());
        let c = Connection::open_in_memory().unwrap();
        c.execute_batch("CREATE TABLE doc_spec (name TEXT PRIMARY KEY, title TEXT, spec TEXT)")
            .unwrap();
        store_specs(&c, &files, NAMES.as_bytes(), &meta).unwrap();
        let text: String = c
            .query_row(
                "SELECT spec FROM doc_spec WHERE name = 'Взаємозалік'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let v: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["fields"][0]["type"], "number");
        assert_eq!(v["fields"][0]["prec"], 2);
        assert_eq!(v["fields"][4]["type"], "composite");
        assert_eq!(v["fields"][4]["options"][0]["target"], "cafe");
        assert_eq!(v["parts"][0]["name"], "Рядки");
        assert_eq!(v["parts"][0]["fields"][0]["type"], "ref");
    }
}
