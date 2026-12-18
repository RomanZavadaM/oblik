//! Невеликий рушій регулярних виразів у обсязі, який вживають схеми XSD M.E.Doc:
//! групи, вибір `|`, класи `[...]`, `\d \s \w`, кількість `? * + {n} {n,m} {n,}`.
//! Вираз у XSD завжди охоплює все значення.
use std::collections::BTreeSet;

type Alt = Vec<Vec<Piece>>;

#[derive(Debug, Clone)]
struct Piece {
    atom: Atom,
    min: u32,
    max: Option<u32>,
}

#[derive(Debug, Clone)]
enum Atom {
    Char(char),
    Any,
    Class(bool, Vec<Item>),
    Group(Alt),
}

#[derive(Debug, Clone)]
enum Item {
    Range(char, char),
    Digit,
    Space,
    Word,
    NotDigit,
    NotSpace,
    NotWord,
}

enum Esc {
    Ch(char),
    Item(Item),
}

/// Розібраний вираз.
#[derive(Debug, Clone)]
pub struct Regex {
    alt: Alt,
}

impl Regex {
    pub fn new(src: &str) -> Result<Regex, String> {
        let mut p = Parser {
            c: src.chars().collect(),
            i: 0,
        };
        let alt = p.alt()?;
        if p.i < p.c.len() {
            return Err(format!("зайвий символ у шаблоні: {src}"));
        }
        Ok(Regex { alt })
    }

    /// Чи відповідає весь рядок виразу.
    pub fn is_match(&self, text: &str) -> bool {
        let chars: Vec<char> = text.chars().collect();
        let start: BTreeSet<usize> = BTreeSet::from([0]);
        alt_step(&self.alt, &chars, &start).contains(&chars.len())
    }
}

struct Parser {
    c: Vec<char>,
    i: usize,
}

impl Parser {
    fn peek(&self) -> Option<char> {
        self.c.get(self.i).copied()
    }

    fn alt(&mut self) -> Result<Alt, String> {
        let mut all = vec![self.seq()?];
        while self.peek() == Some('|') {
            self.i += 1;
            all.push(self.seq()?);
        }
        Ok(all)
    }

    fn seq(&mut self) -> Result<Vec<Piece>, String> {
        let mut pieces = Vec::new();
        while let Some(c) = self.peek() {
            if c == '|' || c == ')' {
                break;
            }
            let atom = self.atom()?;
            let (min, max) = self.quant()?;
            pieces.push(Piece { atom, min, max });
        }
        Ok(pieces)
    }

    fn atom(&mut self) -> Result<Atom, String> {
        let c = self.c[self.i];
        self.i += 1;
        match c {
            '(' => {
                let inner = self.alt()?;
                if self.peek() != Some(')') {
                    return Err("у шаблоні немає закриваючої дужки".to_string());
                }
                self.i += 1;
                Ok(Atom::Group(inner))
            }
            '[' => self.class(),
            '.' => Ok(Atom::Any),
            '\\' => Ok(match self.escape()? {
                Esc::Ch(ch) => Atom::Char(ch),
                Esc::Item(item) => Atom::Class(false, vec![item]),
            }),
            _ => Ok(Atom::Char(c)),
        }
    }

    fn escape(&mut self) -> Result<Esc, String> {
        let Some(c) = self.peek() else {
            return Err("шаблон закінчується на \\".to_string());
        };
        self.i += 1;
        Ok(match c {
            'd' => Esc::Item(Item::Digit),
            'D' => Esc::Item(Item::NotDigit),
            's' => Esc::Item(Item::Space),
            'S' => Esc::Item(Item::NotSpace),
            'w' => Esc::Item(Item::Word),
            'W' => Esc::Item(Item::NotWord),
            'n' => Esc::Ch('\n'),
            't' => Esc::Ch('\t'),
            'r' => Esc::Ch('\r'),
            other => Esc::Ch(other),
        })
    }

    fn class(&mut self) -> Result<Atom, String> {
        let negated = self.peek() == Some('^');
        if negated {
            self.i += 1;
        }
        let mut items = Vec::new();
        loop {
            let Some(c) = self.peek() else {
                return Err("у шаблоні немає закриваючої ]".to_string());
            };
            self.i += 1;
            if c == ']' {
                break;
            }
            let low = if c == '\\' {
                match self.escape()? {
                    Esc::Ch(ch) => ch,
                    Esc::Item(item) => {
                        items.push(item);
                        continue;
                    }
                }
            } else {
                c
            };
            let is_range =
                self.peek() == Some('-') && self.c.get(self.i + 1).is_some_and(|n| *n != ']');
            if is_range {
                self.i += 1;
                let hc = self.c[self.i];
                self.i += 1;
                let high = if hc == '\\' {
                    match self.escape()? {
                        Esc::Ch(ch) => ch,
                        Esc::Item(_) => return Err("діапазон з класом у шаблоні".to_string()),
                    }
                } else {
                    hc
                };
                items.push(Item::Range(low, high));
            } else {
                items.push(Item::Range(low, low));
            }
        }
        Ok(Atom::Class(negated, items))
    }

    fn number(&mut self) -> Result<u32, String> {
        let start = self.i;
        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.i += 1;
        }
        let text: String = self.c[start..self.i].iter().collect();
        text.parse()
            .map_err(|_| "у шаблоні очікувалось число".to_string())
    }

    fn quant(&mut self) -> Result<(u32, Option<u32>), String> {
        match self.peek() {
            Some('?') => {
                self.i += 1;
                Ok((0, Some(1)))
            }
            Some('*') => {
                self.i += 1;
                Ok((0, None))
            }
            Some('+') => {
                self.i += 1;
                Ok((1, None))
            }
            Some('{') => {
                self.i += 1;
                let low = self.number()?;
                let mut high = Some(low);
                if self.peek() == Some(',') {
                    self.i += 1;
                    high = if self.peek() == Some('}') {
                        None
                    } else {
                        Some(self.number()?)
                    };
                }
                if self.peek() != Some('}') {
                    return Err("у шаблоні немає закриваючої }".to_string());
                }
                self.i += 1;
                Ok((low, high))
            }
            _ => Ok((1, Some(1))),
        }
    }
}

fn item_matches(item: &Item, c: char) -> bool {
    match item {
        Item::Range(a, b) => *a <= c && c <= *b,
        Item::Digit => c.is_ascii_digit(),
        Item::Space => matches!(c, ' ' | '\t' | '\n' | '\r'),
        Item::Word => c.is_alphanumeric() || c == '_',
        Item::NotDigit => !c.is_ascii_digit(),
        Item::NotSpace => !matches!(c, ' ' | '\t' | '\n' | '\r'),
        Item::NotWord => !(c.is_alphanumeric() || c == '_'),
    }
}

fn atom_matches(atom: &Atom, c: char) -> bool {
    match atom {
        Atom::Char(x) => *x == c,
        Atom::Any => c != '\n' && c != '\r',
        Atom::Class(negated, items) => items.iter().any(|it| item_matches(it, c)) != *negated,
        Atom::Group(_) => false,
    }
}

fn alt_step(alt: &Alt, s: &[char], from: &BTreeSet<usize>) -> BTreeSet<usize> {
    let mut out = BTreeSet::new();
    for seq in alt {
        out.extend(seq_step(seq, s, from));
    }
    out
}

fn seq_step(seq: &[Piece], s: &[char], from: &BTreeSet<usize>) -> BTreeSet<usize> {
    let mut cur = from.clone();
    for piece in seq {
        cur = piece_step(piece, s, &cur);
        if cur.is_empty() {
            break;
        }
    }
    cur
}

fn atom_step(atom: &Atom, s: &[char], from: &BTreeSet<usize>) -> BTreeSet<usize> {
    if let Atom::Group(inner) = atom {
        return alt_step(inner, s, from);
    }
    let mut out = BTreeSet::new();
    for &i in from {
        if let Some(&c) = s.get(i) {
            if atom_matches(atom, c) {
                out.insert(i + 1);
            }
        }
    }
    out
}

fn piece_step(piece: &Piece, s: &[char], from: &BTreeSet<usize>) -> BTreeSet<usize> {
    let mut result = BTreeSet::new();
    let mut cur = from.clone();
    if piece.min == 0 {
        result.extend(cur.iter().copied());
    }
    let cap = piece.max.unwrap_or(s.len() as u32 + piece.min + 1);
    let mut k = 0u32;
    while k < cap && !cur.is_empty() {
        cur = atom_step(&piece.atom, s, &cur);
        k += 1;
        if k >= piece.min {
            let before = result.len();
            result.extend(cur.iter().copied());
            if piece.max.is_none() && k > piece.min && result.len() == before {
                break;
            }
        }
    }
    result
}
