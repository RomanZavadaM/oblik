//! Бланк — це HTML з полями; він міняється без зміни коду.
//! `{{поле}}`, `{{#список}}…{{/список}}` (також «якщо заповнено»), `{{^поле}}…{{/поле}}` («якщо порожньо»).
use oblik_storage::{Error, Result};
use std::collections::BTreeMap;

#[derive(Debug, Clone)]
pub enum Value {
    Text(String),
    List(Vec<Data>),
}

#[derive(Debug, Clone, Default)]
pub struct Data(BTreeMap<String, Value>);

impl Data {
    pub fn set(&mut self, name: &str, text: impl Into<String>) -> &mut Self {
        self.0.insert(name.into(), Value::Text(text.into()));
        self
    }

    pub fn flag(&mut self, name: &str, on: bool) -> &mut Self {
        self.set(name, if on { "так" } else { "" })
    }

    pub fn list(&mut self, name: &str, rows: Vec<Data>) -> &mut Self {
        self.0.insert(name.into(), Value::List(rows));
        self
    }
}

enum Node<'a> {
    Text(&'a str),
    Field(&'a str),
    Block {
        name: &'a str,
        inverted: bool,
        body: Vec<Node<'a>>,
    },
}

fn parse<'a>(rest: &mut &'a str, open: Option<&str>) -> Result<Vec<Node<'a>>> {
    let broken = || Error("Помилка в бланку: незакрите поле або блок.".into());
    let mut out = Vec::new();
    loop {
        let Some(start) = rest.find("{{") else {
            if open.is_some() {
                return Err(broken());
            }
            out.push(Node::Text(std::mem::take(rest)));
            return Ok(out);
        };
        out.push(Node::Text(&rest[..start]));
        let after = &rest[start + 2..];
        let end = after.find("}}").ok_or_else(broken)?;
        let tag = after[..end].trim();
        *rest = &after[end + 2..];
        if let Some(name) = tag.strip_prefix('/') {
            return if open == Some(name) {
                Ok(out)
            } else {
                Err(broken())
            };
        }
        let block = tag
            .strip_prefix('#')
            .map(|n| (n, false))
            .or_else(|| tag.strip_prefix('^').map(|n| (n, true)));
        out.push(match block {
            Some((name, inverted)) => Node::Block {
                name,
                inverted,
                body: parse(rest, Some(name))?,
            },
            None => Node::Field(tag),
        });
    }
}

fn escape(text: &str, out: &mut String) {
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            c => out.push(c),
        }
    }
}

fn find<'d>(scopes: &[&'d Data], name: &str) -> Option<&'d Value> {
    scopes.iter().rev().find_map(|d| d.0.get(name))
}

fn write<'d>(nodes: &[Node], scopes: &mut Vec<&'d Data>, out: &mut String) {
    for node in nodes {
        match node {
            Node::Text(t) => out.push_str(t),
            Node::Field(name) => {
                if let Some(Value::Text(t)) = find(scopes, name) {
                    escape(t, out);
                }
            }
            Node::Block {
                name,
                inverted,
                body,
            } => {
                let value: Option<&'d Value> = find(scopes, name);
                let empty = match value {
                    None => true,
                    Some(Value::Text(t)) => t.is_empty(),
                    Some(Value::List(l)) => l.is_empty(),
                };
                if *inverted {
                    if empty {
                        write(body, scopes, out);
                    }
                } else if let Some(Value::List(rows)) = value {
                    for row in rows {
                        scopes.push(row);
                        write(body, scopes, out);
                        scopes.pop();
                    }
                } else if !empty {
                    write(body, scopes, out);
                }
            }
        }
    }
}

pub fn render(template: &str, data: &Data) -> Result<String> {
    let mut rest = template;
    let nodes = parse(&mut rest, None)?;
    let mut out = String::new();
    write(&nodes, &mut vec![data], &mut out);
    Ok(out)
}
