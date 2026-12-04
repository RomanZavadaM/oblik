//! Потік подій «початок списку / значення / кінець списку» та читання піддерев.
use crate::tokens::{Tokens, Value};
use std::collections::VecDeque;
use std::io::{self, BufRead};

#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    Int(i64),
    /// Число, записане рядком (дробове).
    Number(String),
    Date(u64),
    Uuid([u8; 16]),
    Text(String),
    Bytes(Vec<u8>),
}

impl Item {
    pub fn text(&self) -> Option<String> {
        match self {
            Item::Text(s) | Item::Number(s) => Some(s.clone()),
            // рядок, усі знаки якого вміщаються в байт, `.dt` пише по байту на знак
            // (Latin-1): так записані, зокрема, нерозривний пробіл і «¶»
            Item::Bytes(b) => Some(b.iter().copied().map(char::from).collect()),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Node {
    Item(Item),
    List(Vec<Node>),
}

impl Node {
    pub fn list(&self) -> &[Node] {
        match self {
            Node::List(l) => l,
            Node::Item(_) => &[],
        }
    }
    pub fn item(&self) -> Option<&Item> {
        match self {
            Node::Item(i) => Some(i),
            Node::List(_) => None,
        }
    }
    pub fn text(&self) -> Option<String> {
        self.item().and_then(Item::text)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Open,
    Item(Item),
    Close,
}

pub struct Events<R> {
    tokens: Tokens<R>,
    queue: VecDeque<Event>,
    number: bool,
}

pub fn broken(what: &str) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        format!("Неочікувана будова файлу: {what}"),
    )
}

impl<R: BufRead> Events<R> {
    pub fn new(input: R) -> Self {
        Events {
            tokens: Tokens::new(input),
            queue: VecDeque::new(),
            number: false,
        }
    }

    pub fn next(&mut self) -> io::Result<Option<Event>> {
        loop {
            if let Some(e) = self.queue.pop_front() {
                return Ok(Some(e));
            }
            let Some(token) = self.tokens.next().transpose()? else {
                return Ok(None);
            };
            if token.close {
                self.queue.push_back(Event::Close);
            }
            if token.open {
                self.queue.push_back(Event::Open);
            }
            let item = match token.value {
                Value::Nothing => continue,
                Value::NumberMark => {
                    self.number = true;
                    continue;
                }
                Value::Int(v) => Item::Int(v),
                Value::Date(v) => Item::Date(v),
                Value::Uuid(v) => Item::Uuid(v),
                Value::Text(v) => Item::Text(v),
                Value::Bytes(v) => Item::Bytes(v),
            };
            let item = match item {
                Item::Bytes(b) if self.number => Item::Number(String::from_utf8_lossy(&b).into()),
                Item::Text(s) if self.number => Item::Number(s),
                other => other,
            };
            self.number = false;
            self.queue.push_back(Event::Item(item));
        }
    }

    /// Решта списку, початок якого вже прочитано.
    pub fn rest(&mut self) -> io::Result<Vec<Node>> {
        let mut stack: Vec<Vec<Node>> = vec![Vec::new()];
        loop {
            match self.next()?.ok_or_else(|| broken("файл обірваний"))? {
                Event::Open => stack.push(Vec::new()),
                Event::Item(i) => stack.last_mut().unwrap().push(Node::Item(i)),
                Event::Close => {
                    let done = stack.pop().unwrap();
                    match stack.last_mut() {
                        Some(parent) => parent.push(Node::List(done)),
                        None => return Ok(done),
                    }
                }
            }
            if stack.len() > 64 {
                return Err(broken("занадто глибока вкладеність"));
            }
        }
    }
}

#[cfg(test)]
mod text_tests {
    use super::Item;

    #[test]
    fn single_byte_strings_keep_their_characters() {
        let item = Item::Bytes(vec![b'1', 0xa0, 0xb6]);
        assert_eq!(item.text().as_deref(), Some("1\u{a0}¶"));
    }
}
