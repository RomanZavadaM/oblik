//! Опис таблиць вивантаження.
use crate::events::{broken, Item, Node};
use std::io;

#[derive(Debug, Clone)]
pub struct Type {
    /// L булеве, N число, T дата, S рядок, B двійкові, R посилання, V версія, E невизначено.
    pub code: u8,
    pub precision: u32,
    /// Таблиця, на яку посилається тип R, якщо вона одна.
    pub target: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Field {
    pub name: String,
    pub types: Vec<Type>,
}

#[derive(Debug, Clone)]
pub struct Table {
    pub name: String,
    /// Для табличної частини: таблиця-власник.
    pub parent: Option<String>,
    pub fields: Vec<Field>,
    /// Власник має роздільник даних, тому рядки табличної частини його повторюють.
    pub separated: bool,
}

fn int(n: Option<&Node>) -> i64 {
    match n.and_then(Node::item) {
        Some(Item::Int(v)) => *v,
        _ => 0,
    }
}

/// Список виду `[кількість, елемент, …]`.
fn counted(n: Option<&Node>) -> &[Node] {
    n.map(Node::list)
        .and_then(|l| l.get(1..))
        .unwrap_or_default()
}

fn field(n: &Node) -> io::Result<Field> {
    let l = n.list();
    let name = l
        .first()
        .and_then(Node::text)
        .ok_or_else(|| broken("поле без назви"))?;
    let types = counted(l.get(2))
        .iter()
        .map(|t| {
            let t = t.list();
            Type {
                code: int(t.first()) as u8,
                precision: int(t.get(2)).clamp(0, 18) as u32,
                target: t.get(3).and_then(Node::text).filter(|s| !s.is_empty()),
            }
        })
        .collect();
    Ok(Field { name, types })
}

fn table(n: &Node, parent: Option<(&str, bool)>, out: &mut Vec<Table>) -> io::Result<()> {
    let l = n.list();
    let short = l
        .first()
        .and_then(Node::text)
        .ok_or_else(|| broken("таблиця без назви"))?;
    let name = match parent {
        Some((p, _)) => format!("{p}.{short}"),
        None => short,
    };
    let fields = counted(l.get(4))
        .iter()
        .map(field)
        .collect::<io::Result<_>>()?;
    let separated = parent.map_or_else(|| !counted(l.get(9)).is_empty(), |(_, s)| s);
    out.push(Table {
        name: name.clone(),
        parent: parent.map(|(p, _)| p.to_string()),
        fields,
        separated,
    });
    if parent.is_none() {
        for sub in counted(l.get(5)) {
            table(sub, Some((&name, separated)), out)?;
        }
    }
    Ok(())
}

/// `node` — перший список розділу даних. Порядок таблиць збігається з порядком даних.
pub fn tables(node: &[Node]) -> io::Result<Vec<Table>> {
    let list = node.get(1).ok_or_else(|| broken("немає опису таблиць"))?;
    let mut out = Vec::new();
    for t in counted(Some(list)) {
        if matches!(t, Node::List(_)) {
            table(t, None, &mut out)?;
        }
    }
    if out.is_empty() {
        return Err(broken("опис таблиць порожній"));
    }
    Ok(out)
}
