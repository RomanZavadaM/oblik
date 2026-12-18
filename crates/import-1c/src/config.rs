//! Назви з конфігурації: текстовий «дужковий» формат і відповідність таблиць метаданим.
use std::collections::HashMap;

#[derive(Debug, PartialEq)]
pub enum Tree {
    Atom(String),
    Quoted(String),
    List(Vec<Tree>),
}

impl Tree {
    pub fn list(&self) -> &[Tree] {
        match self {
            Tree::List(l) => l,
            _ => &[],
        }
    }
    pub(crate) fn atom(&self) -> Option<&str> {
        match self {
            Tree::Atom(a) => Some(a),
            _ => None,
        }
    }
    pub(crate) fn quoted(&self) -> Option<&str> {
        match self {
            Tree::Quoted(a) => Some(a),
            _ => None,
        }
    }
}

/// Розбирає `{a,"b",{c}}`. Повертає перший список або `None`, якщо це не такий текст.
pub fn parse(text: &str) -> Option<Tree> {
    let text = text.trim_start_matches('\u{feff}');
    if !text.trim_start().starts_with('{') {
        return None;
    }
    let mut stack: Vec<Vec<Tree>> = Vec::new();
    let mut chars = text.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        match c {
            '{' if stack.len() < 256 => stack.push(Vec::new()),
            '{' => return None,
            '}' => {
                let done = Tree::List(stack.pop()?);
                match stack.last_mut() {
                    Some(parent) => parent.push(done),
                    None => return Some(done),
                }
            }
            '"' => {
                let mut s = String::new();
                while let Some((_, c)) = chars.next() {
                    if c != '"' {
                        s.push(c);
                    } else if chars.next_if(|(_, n)| *n == '"').is_some() {
                        s.push('"');
                    } else {
                        break;
                    }
                }
                stack.last_mut()?.push(Tree::Quoted(s));
            }
            ',' => {}
            c if c.is_whitespace() => {}
            _ => {
                let mut end = at + c.len_utf8();
                while let Some((i, c)) = chars
                    .next_if(|(_, c)| !matches!(c, ',' | '{' | '}' | '"') && !c.is_whitespace())
                {
                    end = i + c.len_utf8();
                }
                stack
                    .last_mut()?
                    .push(Tree::Atom(text[at..end].to_string()));
            }
        }
    }
    None
}

#[derive(Debug, Clone)]
pub struct Name {
    pub name: String,
    pub title: String,
}

/// Заголовок об'єкта: `{_,{_,_,uuid},"Ім'я",{n,"ru",..,"uk",..},..}`.
pub(crate) fn header(n: &Tree) -> Option<(&str, Name)> {
    let l = n.list();
    if l.len() <= 3 || l[1].list().len() != 3 {
        return None;
    }
    let uuid = l[1].list()[2].atom()?;
    let name = l[2].quoted()?;
    let synonyms = l[3].list();
    let mut title = None;
    for pair in synonyms.get(1..).unwrap_or_default().chunks(2) {
        if let [lang, text] = pair {
            match (lang.quoted(), text.quoted()) {
                (Some("uk"), Some(t)) => title = Some(t),
                (Some("ru"), Some(t)) => title = title.or(Some(t)),
                _ => {}
            }
        }
    }
    Some((
        uuid,
        Name {
            name: name.to_string(),
            title: title.filter(|t| !t.is_empty()).unwrap_or(name).to_string(),
        },
    ))
}

/// Класи складових регістрів у конфігурації: (uuid класу, роль). Склад класу
/// звірено на реальній конфігурації: ресурси, реквізити й виміри регістрів
/// накопичення та ресурси й виміри регістрів відомостей.
const ROLES: [(&str, &str); 5] = [
    ("b64d9a41-1642-11d6-a3c7-0050bae0a776", "resource"),
    ("b64d9a42-1642-11d6-a3c7-0050bae0a776", "attribute"),
    ("b64d9a43-1642-11d6-a3c7-0050bae0a776", "dimension"),
    ("13134202-f60b-11d5-a3c7-0050bae0a776", "resource"),
    ("13134203-f60b-11d5-a3c7-0050bae0a776", "dimension"),
];

/// uuid першого об'єкта з заголовком усередині елемента.
fn first_uuid(n: &Tree) -> Option<&str> {
    if let Some((uuid, _)) = header(n) {
        return Some(uuid);
    }
    n.list().iter().find_map(first_uuid)
}

/// Список `{uuid класу,кількість,елементи…}` дає роль кожному елементу.
fn roles<'a>(n: &'a Tree, found: &mut Vec<(&'a str, &'static str)>) {
    let l = n.list();
    let class = l.first().and_then(Tree::atom);
    let count = l
        .get(1)
        .and_then(Tree::atom)
        .and_then(|c| c.parse::<usize>().ok())
        .filter(|c| c + 2 == l.len());
    let kind = ROLES.iter().find(|(guid, _)| Some(*guid) == class);
    if let (Some((_, role)), Some(_)) = (kind, count) {
        found.extend(l[2..].iter().filter_map(first_uuid).map(|u| (u, *role)));
    }
    for child in l {
        roles(child, found);
    }
}

fn headers<'a>(n: &'a Tree, found: &mut Vec<(&'a str, Name)>) {
    if let Some(h) = header(n) {
        found.push(h);
    }
    for child in n.list() {
        headers(child, found);
    }
}

#[derive(Default)]
pub struct Metadata {
    /// (префікс таблиці або поля, номер) → uuid
    numbers: HashMap<(String, u32), String>,
    any_number: HashMap<u32, String>,
    names: HashMap<String, Name>,
    /// uuid складової регістру → `dimension`, `resource` або `attribute`
    roles: HashMap<String, &'static str>,
    /// uuid переліку → значення в порядку конфігурації
    children: HashMap<String, Vec<Name>>,
    /// ідентифікатор типу, яким у полях позначено посилання на об'єкт → сам об'єкт
    type_ids: HashMap<String, Name>,
}

impl Metadata {
    /// `files`: файли конфігурації з назвою-uuid; `db_names`: файл `DBNames`.
    pub fn new(files: &HashMap<String, Vec<u8>>, db_names: &[u8]) -> Self {
        let mut m = Metadata::default();
        let mut keys: Vec<_> = files.keys().collect();
        keys.sort();
        for key in keys {
            let Some(tree) = parse(&String::from_utf8_lossy(&files[key])) else {
                continue;
            };
            let mut found = Vec::new();
            headers(&tree, &mut found);
            let mut kinds = Vec::new();
            roles(&tree, &mut kinds);
            for (uuid, role) in kinds {
                m.roles.insert(uuid.to_string(), role);
            }
            let object = found
                .iter()
                .find(|(u, _)| *u == key.as_str())
                .map(|(_, n)| n.clone());
            if let Some(object) = object {
                let ids = tree.list().get(1).map(Tree::list).unwrap_or_default();
                for id in ids.iter().skip(1).filter_map(Tree::atom) {
                    m.type_ids
                        .entry(id.to_string())
                        .or_insert_with(|| object.clone());
                }
            }
            let mut own = Vec::new();
            for (uuid, name) in found {
                if uuid != key {
                    own.push(name.clone());
                }
                m.names.entry(uuid.to_string()).or_insert(name);
            }
            m.children.insert(key.clone(), own);
        }
        if let Some(tree) = parse(&String::from_utf8_lossy(db_names)) {
            for e in tree.list().get(1).map(Tree::list).unwrap_or_default() {
                if let [uuid, prefix, number] = e.list() {
                    let (Some(uuid), Some(prefix), Some(number)) = (
                        uuid.atom(),
                        prefix.quoted(),
                        number.atom().and_then(|n| n.parse().ok()),
                    ) else {
                        continue;
                    };
                    m.numbers
                        .insert((prefix.to_string(), number), uuid.to_string());
                    m.any_number
                        .entry(number)
                        .or_insert_with(|| uuid.to_string());
                }
            }
        }
        m
    }

    fn uuid(&self, sql_name: &str) -> Option<&String> {
        let (prefix, number) = split_number(sql_name)?;
        self.numbers
            .get(&(prefix.to_string(), number))
            .filter(|u| self.names.contains_key(*u))
            .or_else(|| self.any_number.get(&number))
    }

    /// Назва об'єкта конфігурації за його uuid.
    pub(crate) fn object_name(&self, uuid: &str) -> Option<&Name> {
        self.names.get(uuid).or_else(|| self.type_ids.get(uuid))
    }

    /// Назва за ім'ям таблиці чи поля в базі, наприклад `Document12` або `Fld34`.
    pub fn name(&self, sql_name: &str) -> Option<&Name> {
        self.names.get(self.uuid(sql_name)?)
    }

    /// Роль колонки регістру за ім'ям поля в базі; `None`, якщо конфігурація її не називає.
    pub fn role(&self, sql_name: &str) -> Option<&'static str> {
        self.roles.get(self.uuid(sql_name)?).copied()
    }

    pub fn enum_values(&self, sql_name: &str) -> &[Name] {
        self.uuid(sql_name)
            .and_then(|u| self.children.get(u))
            .map_or(&[], Vec::as_slice)
    }
}

/// `Document12` → (`Document`, 12).
pub fn split_number(sql_name: &str) -> Option<(&str, u32)> {
    let at = sql_name.find(|c: char| c.is_ascii_digit())?;
    Some((&sql_name[..at], sql_name[at..].parse().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_enum_values() {
        let object = r#"{1,{3,{1,0,aaaa},"Вид",{1,"uk","Вид операції"},""},
            {0,{3,{1,0,bbbb},"Перше",{2,"ru","Первое","uk","Перше значення"},""}}}"#;
        let files = HashMap::from([("aaaa".to_string(), object.as_bytes().to_vec())]);
        let m = Metadata::new(&files, br#"{x,{1,{aaaa,"Enum",7}}}"#);
        assert_eq!(m.name("Enum7").unwrap().title, "Вид операції");
        assert_eq!(m.enum_values("Enum7")[0].title, "Перше значення");
        assert!(m.name("Enum8").is_none());
    }

    #[test]
    fn type_ids_of_references_lead_to_the_object() {
        let object = r#"{1,{3,t1,t2},{0,{1,{1,0,aaaa},"Довідник",{1,"uk","Контрагенти"},"",0,0}}}"#;
        let files = HashMap::from([("aaaa".to_string(), object.as_bytes().to_vec())]);
        let m = Metadata::new(&files, b"{x,{0}}");
        assert_eq!(m.object_name("t2").unwrap().name, "Довідник");
        assert_eq!(m.object_name("aaaa").unwrap().title, "Контрагенти");
        assert!(m.object_name("zz").is_none());
    }

    #[test]
    fn register_members_get_their_roles() {
        let object = r#"{1,{3,{1,0,aaaa},"Рег",{1,"uk","Регістр"},""},
            {b64d9a43-1642-11d6-a3c7-0050bae0a776,1,
              {0,{3,{1,0,bbbb},"Орг",{1,"uk","Організація"},""}}},
            {b64d9a41-1642-11d6-a3c7-0050bae0a776,2,
              {0,{3,{1,0,cccc},"Сума",{1,"uk","Сума"},""}},
              {0,{3,{1,0,dddd},"Кіл",{1,"uk","Кількість"},""}}},
            {b64d9a42-1642-11d6-a3c7-0050bae0a776,0}}"#;
        let files = HashMap::from([("aaaa".to_string(), object.as_bytes().to_vec())]);
        let names = br#"{x,{4,{aaaa,"AccumRg",1},{bbbb,"Fld",2},{cccc,"Fld",3},{dddd,"Fld",4}}}"#;
        let m = Metadata::new(&files, names);
        assert_eq!(m.role("Fld2"), Some("dimension"));
        assert_eq!(m.role("Fld3"), Some("resource"));
        assert_eq!(m.role("Fld4"), Some("resource"));
        assert_eq!(m.role("Fld9"), None);
    }

    #[test]
    fn quotes_and_broken_text() {
        let t = parse("\u{feff}{\"a\"\"b\",12}").unwrap();
        assert_eq!(t.list()[0], Tree::Quoted("a\"b".into()));
        assert!(parse("{{1}").is_none());
        assert!(parse("module text").is_none());
    }
}
