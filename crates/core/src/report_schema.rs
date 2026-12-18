//! Читач схем XSD звітів (M.E.Doc) і перевірка XML за ними.
//! Один читач на всі форми: схема розбирається в модель, за моделлю будується порожній шаблон XML
//! і перевіряється готовий XML (порядок і кількість елементів, типи, переліки, шаблони, межі,
//! знаки після коми, фіксовані значення, обов'язкові атрибути). Формул заповнення схема не містить.
use crate::xsd_regex::Regex;
use std::collections::{BTreeMap, BTreeSet};

/// Найбільша кількість повідомлень про помилки за одну перевірку.
const MAX_ERRORS: usize = 200;

// ---------- XML ----------

/// Елемент розібраного XML.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Node {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub children: Vec<Node>,
    pub text: String,
}

impl Node {
    pub fn attr(&self, key: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }
}

fn local(name: &str) -> &str {
    name.rsplit(':').next().unwrap_or(name)
}

fn unescape(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(p) = rest.find('&') {
        out.push_str(&rest[..p]);
        rest = &rest[p..];
        let replaced = rest
            .find(';')
            .filter(|e| *e <= 10)
            .and_then(|e| entity(&rest[1..e]).map(|c| (c, e)));
        match replaced {
            Some((c, e)) => {
                out.push(c);
                rest = &rest[e + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn entity(name: &str) -> Option<char> {
    match name {
        "lt" => Some('<'),
        "gt" => Some('>'),
        "amp" => Some('&'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        _ => {
            let num = name.strip_prefix('#')?;
            let code = match num.strip_prefix(['x', 'X']) {
                Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                None => num.parse().ok()?,
            };
            char::from_u32(code)
        }
    }
}

struct XmlParser<'a> {
    s: &'a str,
    b: &'a [u8],
    i: usize,
}

impl XmlParser<'_> {
    fn starts(&self, p: &str) -> bool {
        self.s[self.i..].starts_with(p)
    }

    fn skip_ws(&mut self) {
        while self.i < self.b.len() && self.b[self.i].is_ascii_whitespace() {
            self.i += 1;
        }
    }

    fn skip_until(&mut self, end: &str) -> Result<(), String> {
        match self.s[self.i..].find(end) {
            Some(p) => {
                self.i += p + end.len();
                Ok(())
            }
            None => Err(format!("немає закриття {end}")),
        }
    }

    fn prolog(&mut self) -> Result<(), String> {
        loop {
            self.skip_ws();
            if self.starts("<?") {
                self.skip_until("?>")?;
            } else if self.starts("<!--") {
                self.skip_until("-->")?;
            } else if self.starts("<!") {
                self.skip_until(">")?;
            } else {
                return Ok(());
            }
        }
    }

    fn name(&mut self) -> String {
        let start = self.i;
        while self.i < self.b.len() {
            let c = self.b[self.i];
            if c.is_ascii_whitespace() || c == b'=' || c == b'>' || c == b'/' {
                break;
            }
            self.i += 1;
        }
        self.s[start..self.i].to_string()
    }

    fn attribute_value(&mut self) -> Result<String, String> {
        let quote = self.b.get(self.i).copied().unwrap_or(0);
        if quote != b'"' && quote != b'\'' {
            return Err("значення атрибута без лапок".to_string());
        }
        self.i += 1;
        let start = self.i;
        while self.i < self.b.len() && self.b[self.i] != quote {
            self.i += 1;
        }
        if self.i >= self.b.len() {
            return Err("не закрито значення атрибута".to_string());
        }
        let value = unescape(&self.s[start..self.i]);
        self.i += 1;
        Ok(value)
    }

    fn element(&mut self, depth: usize) -> Result<Node, String> {
        if depth > 200 {
            return Err("надто глибока вкладеність".to_string());
        }
        if self.i >= self.b.len() || self.b[self.i] != b'<' {
            return Err(format!("очікувався елемент на позиції {}", self.i));
        }
        self.i += 1;
        let raw = self.name();
        let mut node = Node {
            name: local(&raw).to_string(),
            ..Node::default()
        };
        loop {
            self.skip_ws();
            let Some(&c) = self.b.get(self.i) else {
                return Err("несподіваний кінець".to_string());
            };
            if c == b'/' {
                self.i += 1;
                if self.b.get(self.i) == Some(&b'>') {
                    self.i += 1;
                    return Ok(node);
                }
                return Err(format!("очікувалось > у {raw}"));
            }
            if c == b'>' {
                self.i += 1;
                break;
            }
            let key = self.name();
            if key.is_empty() {
                return Err(format!("помилка в тегу {raw}"));
            }
            self.skip_ws();
            if self.b.get(self.i) == Some(&b'=') {
                self.i += 1;
                self.skip_ws();
                let value = self.attribute_value()?;
                node.attrs.push((key, value));
            } else {
                node.attrs.push((key, String::new()));
            }
        }
        loop {
            if self.i >= self.b.len() {
                return Err(format!("не закрито елемент {raw}"));
            }
            if self.starts("</") {
                self.i += 2;
                let closing = self.name();
                self.skip_ws();
                if self.b.get(self.i) != Some(&b'>') {
                    return Err(format!("очікувалось > у закритті {closing}"));
                }
                self.i += 1;
                if closing != raw {
                    return Err(format!("закриття {closing} замість {raw}"));
                }
                return Ok(node);
            }
            if self.starts("<!--") {
                self.skip_until("-->")?;
            } else if self.starts("<![CDATA[") {
                let start = self.i + 9;
                let Some(p) = self.s[start..].find("]]>") else {
                    return Err("не закрито CDATA".to_string());
                };
                node.text.push_str(&self.s[start..start + p]);
                self.i = start + p + 3;
            } else if self.starts("<?") {
                self.skip_until("?>")?;
            } else if self.b[self.i] == b'<' {
                let child = self.element(depth + 1)?;
                node.children.push(child);
            } else {
                let end = self.s[self.i..]
                    .find('<')
                    .map_or(self.s.len(), |p| self.i + p);
                node.text.push_str(&unescape(&self.s[self.i..end]));
                self.i = end;
            }
        }
    }
}

/// Розбирає XML у дерево. Простори імен відкидаються (лишається локальна назва елемента).
pub fn parse_xml(src: &str) -> Result<Node, String> {
    let text = src.strip_prefix('\u{feff}').unwrap_or(src);
    let mut p = XmlParser {
        s: text,
        b: text.as_bytes(),
        i: 0,
    };
    p.prolog()?;
    p.element(0)
}

/// Текст із байтів windows-1251 (схеми M.E.Doc).
pub fn decode_cp1251(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| cp1251_char(b)).collect()
}

fn cp1251_char(b: u8) -> char {
    match b {
        0..=0x7f => b as char,
        0xC0..=0xFF => char::from_u32(0x410 + u32::from(b - 0xC0)).unwrap_or('?'),
        0xA8 => '\u{401}',
        0xB8 => '\u{451}',
        0xAA => '\u{404}',
        0xBA => '\u{454}',
        0xAF => '\u{407}',
        0xBF => '\u{457}',
        0xB2 => '\u{406}',
        0xB3 => '\u{456}',
        0xA5 => '\u{490}',
        0xB4 => '\u{491}',
        0xB9 => '\u{2116}',
        0xAB => '\u{ab}',
        0xBB => '\u{bb}',
        0xA0 => '\u{a0}',
        0x96 => '\u{2013}',
        0x97 => '\u{2014}',
        0x91 => '\u{2018}',
        0x92 => '\u{2019}',
        0x93 => '\u{201c}',
        0x94 => '\u{201d}',
        0x85 => '\u{2026}',
        _ => '\u{fffd}',
    }
}

// ---------- модель схеми ----------

/// Обмеження простого типу (разом з успадкованими).
#[derive(Debug, Clone, Default)]
pub struct Facets {
    /// Вбудований тип основи без префікса: `string`, `decimal`, `integer`, ...
    pub base: String,
    pub enumeration: Vec<String>,
    /// Кожна група — шаблони одного рівня успадкування (досить одного збігу з групи).
    pub patterns: Vec<Vec<Regex>>,
    pub min_incl: Option<f64>,
    pub max_incl: Option<f64>,
    pub min_excl: Option<f64>,
    pub max_excl: Option<f64>,
    pub length: Option<usize>,
    pub min_length: Option<usize>,
    pub max_length: Option<usize>,
    pub total_digits: Option<usize>,
    pub fraction_digits: Option<usize>,
}

/// Простий тип: назва типу-основи (`xs:...` для вбудованих) і власні обмеження.
#[derive(Debug, Clone)]
pub struct SimpleDef {
    pub base_name: String,
    pub facets: Facets,
}

#[derive(Debug, Clone)]
pub enum TypeDef {
    Simple(Box<SimpleDef>),
    Complex(Complex),
}

#[derive(Debug, Clone)]
pub enum TypeRef {
    Named(String),
    Inline(Box<TypeDef>),
    Any,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Seq,
    Choice,
    All,
}

#[derive(Debug, Clone)]
pub struct Particle {
    pub name: String,
    pub ty: TypeRef,
    pub min: u32,
    pub max: Option<u32>,
    pub fixed: Option<String>,
    pub nillable: bool,
}

#[derive(Debug, Clone)]
pub enum Item {
    El(Particle),
    Grp(Group),
}

#[derive(Debug, Clone)]
pub struct Group {
    pub kind: Kind,
    pub items: Vec<Item>,
    pub min: u32,
    pub max: Option<u32>,
}

#[derive(Debug, Clone)]
pub struct AttrDef {
    pub name: String,
    pub ty: TypeRef,
    pub required: bool,
    pub fixed: Option<String>,
}

/// Складний тип: вміст (послідовність, вибір або набір), атрибути й, для типів
/// «простий вміст з атрибутами» (клітинки таблиць), тип тексту.
#[derive(Debug, Clone, Default)]
pub struct Complex {
    pub group: Option<Group>,
    pub attrs: Vec<AttrDef>,
    pub text_base: Option<String>,
}

/// Розібрана схема з усіма підключеннями.
#[derive(Debug, Clone, Default)]
pub struct Schema {
    pub types: BTreeMap<String, TypeDef>,
    pub roots: BTreeMap<String, Particle>,
}

fn type_name(value: &str) -> String {
    match value.split_once(':') {
        Some(("xs" | "xsd", rest)) => format!("xs:{rest}"),
        Some((_, rest)) => rest.to_string(),
        None => value.to_string(),
    }
}

fn occurs(n: &Node) -> (u32, Option<u32>) {
    let min = n
        .attr("minOccurs")
        .and_then(|v| v.parse().ok())
        .unwrap_or(1);
    let max = match n.attr("maxOccurs") {
        None => Some(1),
        Some("unbounded") => None,
        Some(v) => Some(v.parse().unwrap_or(1)),
    };
    (min, max)
}

fn build_facets(restriction: &Node) -> Result<Facets, String> {
    let mut f = Facets::default();
    let mut group = Vec::new();
    for c in &restriction.children {
        let Some(value) = c.attr("value") else {
            continue;
        };
        match c.name.as_str() {
            "enumeration" => f.enumeration.push(value.to_string()),
            "pattern" => group.push(Regex::new(value)?),
            "minInclusive" => f.min_incl = value.parse().ok(),
            "maxInclusive" => f.max_incl = value.parse().ok(),
            "minExclusive" => f.min_excl = value.parse().ok(),
            "maxExclusive" => f.max_excl = value.parse().ok(),
            "length" => f.length = value.parse().ok(),
            "minLength" => f.min_length = value.parse().ok(),
            "maxLength" => f.max_length = value.parse().ok(),
            "totalDigits" => f.total_digits = value.parse().ok(),
            "fractionDigits" => f.fraction_digits = value.parse().ok(),
            _ => {}
        }
    }
    if !group.is_empty() {
        f.patterns.push(group);
    }
    Ok(f)
}

fn build_simple(n: &Node) -> Result<SimpleDef, String> {
    match n.children.iter().find(|c| c.name == "restriction") {
        Some(r) => Ok(SimpleDef {
            base_name: r
                .attr("base")
                .map_or_else(|| "xs:anySimpleType".to_string(), type_name),
            facets: build_facets(r)?,
        }),
        None => Ok(SimpleDef {
            base_name: "xs:anySimpleType".to_string(),
            facets: Facets::default(),
        }),
    }
}

fn build_type_ref(n: &Node) -> Result<TypeRef, String> {
    if let Some(t) = n.attr("type") {
        return Ok(TypeRef::Named(type_name(t)));
    }
    for c in &n.children {
        match c.name.as_str() {
            "complexType" => {
                return Ok(TypeRef::Inline(Box::new(TypeDef::Complex(build_complex(
                    c,
                )?))));
            }
            "simpleType" => {
                return Ok(TypeRef::Inline(Box::new(TypeDef::Simple(Box::new(
                    build_simple(c)?,
                )))));
            }
            _ => {}
        }
    }
    Ok(TypeRef::Any)
}

fn build_particle(n: &Node) -> Result<Particle, String> {
    let name = n
        .attr("name")
        .or_else(|| n.attr("ref"))
        .map(|v| local(v).to_string())
        .unwrap_or_default();
    let (min, max) = occurs(n);
    Ok(Particle {
        name,
        ty: build_type_ref(n)?,
        min,
        max,
        fixed: n.attr("fixed").map(str::to_string),
        nillable: n.attr("nillable") == Some("true"),
    })
}

fn build_group(n: &Node, kind: Kind) -> Result<Group, String> {
    let mut items = Vec::new();
    for c in &n.children {
        match c.name.as_str() {
            "element" => items.push(Item::El(build_particle(c)?)),
            "sequence" => items.push(Item::Grp(build_group(c, Kind::Seq)?)),
            "choice" => items.push(Item::Grp(build_group(c, Kind::Choice)?)),
            "all" => items.push(Item::Grp(build_group(c, Kind::All)?)),
            _ => {}
        }
    }
    let (min, max) = occurs(n);
    Ok(Group {
        kind,
        items,
        min,
        max,
    })
}

fn build_attr(n: &Node) -> Result<AttrDef, String> {
    Ok(AttrDef {
        name: n.attr("name").unwrap_or_default().to_string(),
        ty: build_type_ref(n)?,
        required: n.attr("use") == Some("required"),
        fixed: n.attr("fixed").map(str::to_string),
    })
}

fn build_complex(n: &Node) -> Result<Complex, String> {
    let mut c = Complex::default();
    for ch in &n.children {
        match ch.name.as_str() {
            "sequence" => c.group = Some(build_group(ch, Kind::Seq)?),
            "choice" => c.group = Some(build_group(ch, Kind::Choice)?),
            "all" => c.group = Some(build_group(ch, Kind::All)?),
            "attribute" => c.attrs.push(build_attr(ch)?),
            "simpleContent" => {
                for ext in &ch.children {
                    if ext.name == "extension" || ext.name == "restriction" {
                        c.text_base = ext.attr("base").map(type_name);
                        for a in ext.children.iter().filter(|a| a.name == "attribute") {
                            c.attrs.push(build_attr(a)?);
                        }
                    }
                }
            }
            _ => {}
        }
    }
    Ok(c)
}

fn merge(base: &mut Facets, own: &Facets) {
    if !own.enumeration.is_empty() {
        base.enumeration = own.enumeration.clone();
    }
    base.patterns.extend(own.patterns.iter().cloned());
    base.min_incl = own.min_incl.or(base.min_incl);
    base.max_incl = own.max_incl.or(base.max_incl);
    base.min_excl = own.min_excl.or(base.min_excl);
    base.max_excl = own.max_excl.or(base.max_excl);
    base.length = own.length.or(base.length);
    base.min_length = own.min_length.or(base.min_length);
    base.max_length = own.max_length.or(base.max_length);
    base.total_digits = own.total_digits.or(base.total_digits);
    base.fraction_digits = own.fraction_digits.or(base.fraction_digits);
}

/// Результат розкриття посилання на тип.
enum Resolved<'a> {
    Simple(Box<Facets>),
    Complex(&'a Complex),
    Any,
}

/// Розбирає схему; `include` розкриваються через `resolver` (ім'я файла → вміст).
pub fn parse_schema(
    src: &str,
    resolver: &dyn Fn(&str) -> Option<String>,
) -> Result<Schema, String> {
    let mut schema = Schema::default();
    schema.load(src, resolver, 0)?;
    Ok(schema)
}

impl Schema {
    fn load(
        &mut self,
        src: &str,
        resolver: &dyn Fn(&str) -> Option<String>,
        depth: usize,
    ) -> Result<(), String> {
        let root = parse_xml(src)?;
        if root.name != "schema" {
            return Err(format!("корінь {} замість schema", root.name));
        }
        for ch in &root.children {
            match ch.name.as_str() {
                "include" | "import" => {
                    let location = ch.attr("schemaLocation");
                    if let (Some(loc), true) = (location, depth < 8) {
                        if let Some(text) = resolver(loc) {
                            self.load(&text, resolver, depth + 1)?;
                        }
                    }
                }
                "simpleType" => {
                    let name = ch.attr("name").unwrap_or_default().to_string();
                    let def = TypeDef::Simple(Box::new(build_simple(ch)?));
                    self.types.insert(name, def);
                }
                "complexType" => {
                    let name = ch.attr("name").unwrap_or_default().to_string();
                    self.types
                        .insert(name, TypeDef::Complex(build_complex(ch)?));
                }
                "element" => {
                    let p = build_particle(ch)?;
                    self.roots.insert(p.name.clone(), p);
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn facets_of_name(&self, name: &str, depth: usize) -> Result<Facets, String> {
        if let Some(builtin) = name.strip_prefix("xs:") {
            return Ok(Facets {
                base: builtin.to_string(),
                ..Facets::default()
            });
        }
        if depth > 30 {
            return Err(format!("тип {name} посилається сам на себе"));
        }
        match self.types.get(name) {
            Some(TypeDef::Simple(sd)) => self.facets_of_def(sd, depth + 1),
            Some(TypeDef::Complex(_)) => Err(format!("тип {name} не простий")),
            None => Ok(Facets {
                base: "anySimpleType".to_string(),
                ..Facets::default()
            }),
        }
    }

    fn facets_of_def(&self, sd: &SimpleDef, depth: usize) -> Result<Facets, String> {
        let mut f = self.facets_of_name(&sd.base_name, depth)?;
        merge(&mut f, &sd.facets);
        Ok(f)
    }

    fn resolve<'a>(&'a self, r: &'a TypeRef) -> Result<Resolved<'a>, String> {
        match r {
            TypeRef::Any => Ok(Resolved::Any),
            TypeRef::Named(n) => {
                if n == "xs:anyType" {
                    return Ok(Resolved::Any);
                }
                match self.types.get(n) {
                    Some(TypeDef::Complex(c)) => Ok(Resolved::Complex(c)),
                    Some(TypeDef::Simple(_)) | None => {
                        Ok(Resolved::Simple(Box::new(self.facets_of_name(n, 0)?)))
                    }
                }
            }
            TypeRef::Inline(td) => match &**td {
                TypeDef::Complex(c) => Ok(Resolved::Complex(c)),
                TypeDef::Simple(sd) => Ok(Resolved::Simple(Box::new(self.facets_of_def(sd, 0)?))),
            },
        }
    }

    // ---------- порожній шаблон ----------

    /// Порожній шаблон XML для кореня: обов'язкові елементи й атрибути, фіксовані значення
    /// вже вписано, решта порожня. Кодування в заголовку — windows-1251.
    pub fn skeleton(&self, root: &str) -> Result<String, String> {
        let p = self
            .roots
            .get(root)
            .ok_or_else(|| format!("у схемі немає кореня {root}"))?;
        let mut out = String::from("<?xml version=\"1.0\" encoding=\"windows-1251\"?>\n");
        self.emit(p, 0, &mut out)?;
        Ok(out)
    }

    fn emit(&self, p: &Particle, depth: usize, out: &mut String) -> Result<(), String> {
        if depth > 40 {
            return Err("шаблон надто глибокий".to_string());
        }
        let pad = "\t".repeat(depth);
        let mut attrs = String::new();
        let mut body = String::new();
        let text = p.fixed.clone().unwrap_or_default();
        if let Resolved::Complex(c) = self.resolve(&p.ty)? {
            for a in c.attrs.iter().filter(|a| a.required) {
                let v = a.fixed.clone().unwrap_or_default();
                attrs.push_str(&format!(" {}=\"{}\"", a.name, escape(&v)));
            }
            if let Some(g) = &c.group {
                self.emit_group(g, depth + 1, &mut body)?;
            }
        }
        if body.is_empty() {
            out.push_str(&format!(
                "{pad}<{0}{attrs}>{1}</{0}>\n",
                p.name,
                escape(&text)
            ));
        } else {
            out.push_str(&format!("{pad}<{0}{attrs}>\n{body}{pad}</{0}>\n", p.name));
        }
        Ok(())
    }

    fn emit_group(&self, g: &Group, depth: usize, out: &mut String) -> Result<(), String> {
        if g.min == 0 {
            return Ok(());
        }
        let take = if g.kind == Kind::Choice {
            1
        } else {
            g.items.len()
        };
        for item in g.items.iter().take(take) {
            match item {
                Item::El(p) if p.min >= 1 => self.emit(p, depth, out)?,
                Item::Grp(inner) => self.emit_group(inner, depth, out)?,
                Item::El(_) => {}
            }
        }
        Ok(())
    }

    // ---------- перевірка ----------

    /// Перевіряє XML за схемою. Порожній результат — помилок не знайдено.
    pub fn validate(&self, root: &str, xml: &str) -> Vec<String> {
        let doc = match parse_xml(xml) {
            Ok(d) => d,
            Err(e) => return vec![format!("XML не розібрано: {e}")],
        };
        let Some(p) = self.roots.get(root) else {
            return vec![format!("у схемі немає кореня {root}")];
        };
        if doc.name != root {
            return vec![format!("корінь {} замість {root}", doc.name)];
        }
        let mut out = Vec::new();
        self.check_node(p, &doc, root, &mut out);
        out
    }

    fn check_node(&self, p: &Particle, node: &Node, path: &str, out: &mut Vec<String>) {
        if out.len() >= MAX_ERRORS {
            return;
        }
        if p.nillable && node.attr("xsi:nil") == Some("true") {
            return;
        }
        let resolved = match self.resolve(&p.ty) {
            Ok(r) => r,
            Err(e) => {
                out.push(format!("{path}: {e}"));
                return;
            }
        };
        match resolved {
            Resolved::Any => {}
            Resolved::Simple(f) => {
                if !node.children.is_empty() {
                    out.push(format!("{path}: у простому елементі є вкладені елементи"));
                    return;
                }
                check_attrs(&[], node, path, self, out);
                check_text(&f, &node.text, p.fixed.as_deref(), p.nillable, path, out);
            }
            Resolved::Complex(c) => {
                check_attrs(&c.attrs, node, path, self, out);
                if let Some(base) = &c.text_base {
                    if !node.children.is_empty() {
                        out.push(format!("{path}: у елементі з текстом є вкладені елементи"));
                        return;
                    }
                    match self.facets_of_name(base, 0) {
                        Ok(f) => check_text(&f, &node.text, None, p.nillable, path, out),
                        Err(e) => out.push(format!("{path}: {e}")),
                    }
                } else if let Some(g) = &c.group {
                    self.check_children(g, node, path, out);
                } else if !node.children.is_empty() {
                    out.push(format!("{path}: елемент має бути порожнім"));
                }
            }
        }
    }

    fn check_children(&self, g: &Group, node: &Node, path: &str, out: &mut Vec<String>) {
        let ch = &node.children;
        let mut far = 0usize;
        let start: BTreeSet<usize> = BTreeSet::from([0]);
        let ends = self.group_rep(g, ch, &start, &mut far);
        if !ends.contains(&ch.len()) {
            if far < ch.len() {
                out.push(format!(
                    "{path}: елемент {} зайвий або стоїть не на своєму місці",
                    ch[far].name
                ));
            } else {
                let last = ch.last().map_or("початку", |n| n.name.as_str());
                out.push(format!(
                    "{path}: не вистачає обов'язкових елементів після {last}"
                ));
            }
        }
        let mut particles: Vec<&Particle> = Vec::new();
        collect_particles(g, &mut particles);
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        for child in ch {
            let Some(p) = particles.iter().find(|p| p.name == child.name) else {
                continue;
            };
            let n = counts.entry(child.name.as_str()).or_insert(0);
            *n += 1;
            let child_path = if p.max == Some(1) {
                format!("{path}/{}", child.name)
            } else {
                format!("{path}/{}[{}]", child.name, n)
            };
            self.check_node(p, child, &child_path, out);
        }
    }

    fn group_rep(
        &self,
        g: &Group,
        ch: &[Node],
        from: &BTreeSet<usize>,
        far: &mut usize,
    ) -> BTreeSet<usize> {
        repeat(g.min, g.max, from, ch.len(), far, &mut |cur, far| {
            self.group_once(g, ch, cur, far)
        })
    }

    fn group_once(
        &self,
        g: &Group,
        ch: &[Node],
        from: &BTreeSet<usize>,
        far: &mut usize,
    ) -> BTreeSet<usize> {
        if g.items.is_empty() {
            return from.clone();
        }
        match g.kind {
            Kind::Seq => {
                let mut cur = from.clone();
                for it in &g.items {
                    cur = self.item_rep(it, ch, &cur, far);
                    if cur.is_empty() {
                        break;
                    }
                }
                cur
            }
            Kind::Choice => {
                let mut out = BTreeSet::new();
                for it in &g.items {
                    out.extend(self.item_rep(it, ch, from, far));
                }
                out
            }
            Kind::All => {
                let mut out = BTreeSet::new();
                for &st in from {
                    out.extend(all_from(g, ch, st, far));
                }
                out
            }
        }
    }

    fn item_rep(
        &self,
        it: &Item,
        ch: &[Node],
        from: &BTreeSet<usize>,
        far: &mut usize,
    ) -> BTreeSet<usize> {
        match it {
            Item::El(p) => repeat(p.min, p.max, from, ch.len(), far, &mut |cur, far| {
                let mut o = BTreeSet::new();
                for &i in cur {
                    if i < ch.len() && ch[i].name == p.name {
                        o.insert(i + 1);
                        if i + 1 > *far {
                            *far = i + 1;
                        }
                    }
                }
                o
            }),
            Item::Grp(g2) => self.group_rep(g2, ch, from, far),
        }
    }
}

fn collect_particles<'a>(g: &'a Group, out: &mut Vec<&'a Particle>) {
    for it in &g.items {
        match it {
            Item::El(p) => out.push(p),
            Item::Grp(inner) => collect_particles(inner, out),
        }
    }
}

fn all_from(g: &Group, ch: &[Node], start: usize, far: &mut usize) -> BTreeSet<usize> {
    let mut counts: BTreeMap<&str, u32> = BTreeMap::new();
    let mut i = start;
    while i < ch.len() {
        let name = ch[i].name.as_str();
        let allowed = g.items.iter().any(|it| match it {
            Item::El(p) => {
                let used = counts.get(name).copied().unwrap_or(0);
                p.name == name && p.max.map_or(true, |m| used < m)
            }
            Item::Grp(_) => false,
        });
        if !allowed {
            break;
        }
        *counts.entry(name).or_insert(0) += 1;
        i += 1;
    }
    if i > *far {
        *far = i;
    }
    let complete = g.items.iter().all(|it| match it {
        Item::El(p) => counts.get(p.name.as_str()).copied().unwrap_or(0) >= p.min,
        Item::Grp(_) => true,
    });
    if complete {
        BTreeSet::from([i])
    } else {
        BTreeSet::new()
    }
}

type Step<'a> = dyn FnMut(&BTreeSet<usize>, &mut usize) -> BTreeSet<usize> + 'a;

/// Повторення кроку від `min` до `max` разів над множиною позицій.
fn repeat(
    min: u32,
    max: Option<u32>,
    from: &BTreeSet<usize>,
    limit: usize,
    far: &mut usize,
    step: &mut Step,
) -> BTreeSet<usize> {
    let mut result = BTreeSet::new();
    let mut cur = from.clone();
    if min == 0 {
        result.extend(cur.iter().copied());
    }
    let cap = max.unwrap_or(limit as u32 + min + 1);
    let mut k = 0u32;
    while k < cap && !cur.is_empty() {
        cur = step(&cur, far);
        k += 1;
        if k >= min {
            let before = result.len();
            result.extend(cur.iter().copied());
            if max.is_none() && k > min && result.len() == before {
                break;
            }
        }
    }
    result
}

fn check_attrs(defs: &[AttrDef], node: &Node, path: &str, schema: &Schema, out: &mut Vec<String>) {
    for d in defs {
        match node.attr(&d.name) {
            None => {
                if d.required {
                    out.push(format!("{path}: немає обов'язкового атрибута {}", d.name));
                }
            }
            Some(v) => {
                let p = format!("{path}/@{}", d.name);
                match schema.resolve(&d.ty) {
                    Ok(Resolved::Simple(f)) => {
                        check_text(&f, v, d.fixed.as_deref(), false, &p, out);
                    }
                    Ok(_) => {}
                    Err(e) => out.push(format!("{p}: {e}")),
                }
            }
        }
    }
    for (k, _) in &node.attrs {
        let known = defs.iter().any(|d| &d.name == k);
        if !known && !k.starts_with("xmlns") && !k.starts_with("xsi:") {
            out.push(format!("{path}: невідомий атрибут {k}"));
        }
    }
}

const INT_BASES: [&str; 13] = [
    "integer",
    "int",
    "long",
    "short",
    "byte",
    "nonNegativeInteger",
    "positiveInteger",
    "negativeInteger",
    "nonPositiveInteger",
    "unsignedLong",
    "unsignedInt",
    "unsignedShort",
    "unsignedByte",
];

fn is_int(v: &str) -> bool {
    let d = v.strip_prefix(['+', '-']).unwrap_or(v);
    !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit())
}

/// Кількість цифр без ведучих нулів і кінцевих нулів дробу: (усього, після коми).
fn decimal_digits(v: &str) -> Option<(usize, usize)> {
    let d = v.strip_prefix(['+', '-']).unwrap_or(v);
    let (int_part, frac_part) = d.split_once('.').unwrap_or((d, ""));
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    if !digits(int_part) || !digits(frac_part) || (int_part.is_empty() && frac_part.is_empty()) {
        return None;
    }
    let int_len = int_part.trim_start_matches('0').len();
    let frac_len = frac_part.trim_end_matches('0').len();
    Some((int_len + frac_len, frac_len))
}

fn check_text(
    f: &Facets,
    raw: &str,
    fixed: Option<&str>,
    nillable: bool,
    path: &str,
    out: &mut Vec<String>,
) {
    let base = f.base.as_str();
    let keep_ws = matches!(base, "string" | "anySimpleType");
    let v = if keep_ws { raw } else { raw.trim() };
    if let Some(fx) = fixed {
        if v != fx {
            out.push(format!("{path}: значення має бути «{fx}»"));
            return;
        }
    }
    let is_int_base = INT_BASES.contains(&base);
    let is_dec_base = matches!(base, "decimal" | "float" | "double");
    let numeric = is_int_base || is_dec_base;
    if v.is_empty() && (numeric || matches!(base, "date" | "boolean" | "gYear")) {
        if !nillable {
            out.push(format!("{path}: порожнє значення"));
        }
        return;
    }
    let mut number: Option<f64> = None;
    if is_int_base {
        if !is_int(v) {
            out.push(format!("{path}: «{v}» не ціле число"));
            return;
        }
        let unsigned = base.starts_with("unsigned") || base == "nonNegativeInteger";
        if (unsigned || base == "positiveInteger") && v.starts_with('-') {
            out.push(format!("{path}: «{v}» від'ємне число"));
            return;
        }
        if base == "positiveInteger" && v.trim_start_matches(['+', '0']).is_empty() {
            out.push(format!("{path}: «{v}» має бути більше нуля"));
            return;
        }
        number = v.parse().ok();
    } else if is_dec_base {
        if base == "decimal" && decimal_digits(v).is_none() {
            out.push(format!("{path}: «{v}» не десяткове число"));
            return;
        }
        number = v.parse().ok();
        if number.is_none() {
            out.push(format!("{path}: «{v}» не число"));
            return;
        }
    } else if base == "boolean" && !matches!(v, "true" | "false" | "0" | "1") {
        out.push(format!("{path}: «{v}» не логічне значення"));
        return;
    } else if base == "gYear" && !(v.len() == 4 && v.bytes().all(|b| b.is_ascii_digit())) {
        out.push(format!("{path}: «{v}» не рік"));
        return;
    } else if base == "date" && !is_iso_date(v) {
        out.push(format!("{path}: «{v}» не дата РРРР-ММ-ДД"));
        return;
    }
    if !f.enumeration.is_empty() && !f.enumeration.iter().any(|e| e == v) {
        out.push(format!("{path}: «{v}» немає в переліку дозволених значень"));
    }
    for group in &f.patterns {
        if !group.iter().any(|r| r.is_match(v)) {
            out.push(format!("{path}: «{v}» не відповідає шаблону"));
        }
    }
    if let Some(n) = number {
        check_bounds(f, n, v, path, out);
        if let Some((total, frac)) = decimal_digits(v) {
            if f.total_digits.is_some_and(|t| total > t) {
                out.push(format!("{path}: «{v}» має забагато цифр"));
            }
            if f.fraction_digits.is_some_and(|t| frac > t) {
                out.push(format!("{path}: «{v}» має забагато знаків після коми"));
            }
        }
    }
    let len = v.chars().count();
    if f.length.is_some_and(|l| len != l) {
        out.push(format!(
            "{path}: довжина значення має бути рівно {}",
            f.length.unwrap_or(0)
        ));
    }
    if f.min_length.is_some_and(|l| len < l) {
        out.push(format!("{path}: значення закоротке"));
    }
    if f.max_length.is_some_and(|l| len > l) {
        out.push(format!("{path}: значення задовге"));
    }
}

fn check_bounds(f: &Facets, n: f64, v: &str, path: &str, out: &mut Vec<String>) {
    if f.min_incl.is_some_and(|m| n < m) {
        out.push(format!("{path}: «{v}» менше за найменше допустиме"));
    }
    if f.max_incl.is_some_and(|m| n > m) {
        out.push(format!("{path}: «{v}» більше за найбільше допустиме"));
    }
    if f.min_excl.is_some_and(|m| n <= m) {
        out.push(format!("{path}: «{v}» не більше за нижню межу"));
    }
    if f.max_excl.is_some_and(|m| n >= m) {
        out.push(format!("{path}: «{v}» не менше за верхню межу"));
    }
}

fn is_iso_date(v: &str) -> bool {
    let b = v.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b.iter()
            .enumerate()
            .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    const COMMON: &str = r#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema">
  <xs:simpleType name="Money">
    <xs:restriction base="xs:decimal">
      <xs:totalDigits value="10"/>
      <xs:fractionDigits value="2"/>
      <xs:minInclusive value="0"/>
    </xs:restriction>
  </xs:simpleType>
</xs:schema>"#;

    const MAIN: &str = r#"<?xml version="1.0" encoding="windows-1251"?>
<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema">
  <xs:include schemaLocation="common.xsd"/>
  <xs:simpleType name="Kind">
    <xs:restriction base="xs:string">
      <xs:enumeration value="A"/>
      <xs:enumeration value="B"/>
    </xs:restriction>
  </xs:simpleType>
  <xs:simpleType name="Dt">
    <xs:restriction base="xs:string">
      <xs:pattern value="(0[1-9]|[12]\d|3[01])\.(0[1-9]|1[0-2])\.\d\d\d\d"/>
    </xs:restriction>
  </xs:simpleType>
  <xs:element name="DOC" type="DocType"/>
  <xs:complexType name="DocType">
    <xs:sequence>
      <xs:element name="HEAD">
        <xs:complexType>
          <xs:sequence>
            <xs:element name="CODE" type="xs:string" fixed="X01"/>
            <xs:element name="KIND" type="Kind"/>
            <xs:element name="DATE" type="Dt" minOccurs="0"/>
          </xs:sequence>
        </xs:complexType>
      </xs:element>
      <xs:element name="BODY">
        <xs:complexType>
          <xs:sequence>
            <xs:element name="SUM" type="Money"/>
            <xs:element name="ROW" minOccurs="0" maxOccurs="unbounded">
              <xs:complexType>
                <xs:simpleContent>
                  <xs:extension base="Money">
                    <xs:attribute name="ROWNUM" type="xs:positiveInteger" use="required"/>
                  </xs:extension>
                </xs:simpleContent>
              </xs:complexType>
            </xs:element>
            <xs:choice>
              <xs:element name="P1" type="xs:string"/>
              <xs:element name="P2" type="xs:string"/>
            </xs:choice>
          </xs:sequence>
        </xs:complexType>
      </xs:element>
    </xs:sequence>
  </xs:complexType>
</xs:schema>"#;

    const GOOD: &str = "<DOC><HEAD><CODE>X01</CODE><KIND>A</KIND><DATE>05.03.2026</DATE></HEAD>\
        <BODY><SUM>10.50</SUM><ROW ROWNUM=\"1\">3.00</ROW><ROW ROWNUM=\"2\">4</ROW>\
        <P2>t</P2></BODY></DOC>";

    fn schema() -> Schema {
        let resolver = |name: &str| (name == "common.xsd").then(|| COMMON.to_string());
        parse_schema(MAIN, &resolver).unwrap()
    }

    fn has(errors: &[String], needle: &str) -> bool {
        errors.iter().any(|e| e.contains(needle))
    }

    #[test]
    fn xml_parser_reads_entities_attributes_and_cdata() {
        let n = parse_xml(
            "<?xml version=\"1.0\"?><!-- c --><a x=\"1&amp;2\"><b>&lt;&#1030;&#x41;</b><c/>\
             <d><![CDATA[<raw>]]></d></a>",
        )
        .unwrap();
        assert_eq!(n.name, "a");
        assert_eq!(n.attr("x"), Some("1&2"));
        assert_eq!(n.children[0].text, "<І\u{41}");
        assert_eq!(n.children[1].name, "c");
        assert_eq!(n.children[2].text, "<raw>");
        assert!(parse_xml("<a><b></a>").is_err());
        assert!(parse_xml("<a>").is_err());
    }

    #[test]
    fn cp1251_decoding_covers_ukrainian_letters() {
        let bytes = [0xC7, 0x2D, 0xEF, 0xB3, 0xE4, 0xBF, 0xB2, 0xBA, 0xB4];
        assert_eq!(decode_cp1251(&bytes), "З-підїІєґ");
    }

    #[test]
    fn regex_covers_patterns_used_by_schemas() {
        let date = Regex::new(r"(0[1-9]|[12]\d|3[01])\.(0[1-9]|1[0-2])\.\d\d\d\d").unwrap();
        assert!(date.is_match("05.03.2026"));
        assert!(!date.is_match("35.03.2026"));
        assert!(!date.is_match("05.03.202"));
        let list = Regex::new("([0-9]{2})([;][0-9]{2})*").unwrap();
        assert!(list.is_match("01;02;03"));
        assert!(!list.is_match("01;2"));
        let num = Regex::new(r"\-{0,1}[0-9]+(\.[0-9]{1,5}){0,1}").unwrap();
        assert!(num.is_match("-12.5"));
        assert!(num.is_match("7"));
        assert!(!num.is_match("1."));
        let bit = Regex::new("0|1").unwrap();
        assert!(bit.is_match("0"));
        assert!(!bit.is_match("01"));
        let range = Regex::new("[+-=]+").unwrap();
        assert!(range.is_match("+,-.="));
        assert!(Regex::new("([0-9]").is_err());
    }

    #[test]
    fn valid_document_has_no_errors() {
        assert_eq!(schema().validate("DOC", GOOD), Vec::<String>::new());
    }

    #[test]
    fn invalid_values_are_reported_with_path() {
        let s = schema();
        let bad_kind = GOOD.replace("<KIND>A</KIND>", "<KIND>C</KIND>");
        assert!(has(&s.validate("DOC", &bad_kind), "DOC/HEAD/KIND"));
        let bad_date = GOOD.replace("05.03.2026", "31.13.2026");
        assert!(has(&s.validate("DOC", &bad_date), "DATE"));
        let bad_code = GOOD.replace("X01", "X02");
        assert!(has(&s.validate("DOC", &bad_code), "має бути «X01»"));
        let negative = GOOD.replace("<SUM>10.50", "<SUM>-1");
        assert!(has(&s.validate("DOC", &negative), "SUM"));
        let long_fraction = GOOD.replace("<SUM>10.50", "<SUM>1.234");
        assert!(has(&s.validate("DOC", &long_fraction), "після коми"));
        let no_number = GOOD.replace(" ROWNUM=\"2\"", "");
        assert!(has(
            &s.validate("DOC", &no_number),
            "ROW[2]: немає обов'язкового атрибута"
        ));
        let zero_row = GOOD.replace("ROWNUM=\"1\"", "ROWNUM=\"0\"");
        assert!(has(&s.validate("DOC", &zero_row), "ROWNUM"));
    }

    #[test]
    fn structure_errors_are_reported() {
        let s = schema();
        let no_choice = GOOD.replace("<P2>t</P2>", "");
        assert!(has(&s.validate("DOC", &no_choice), "не вистачає"));
        let two_choices = GOOD.replace("<P2>t</P2>", "<P1>a</P1><P2>t</P2>");
        assert!(has(&s.validate("DOC", &two_choices), "зайвий"));
        let swapped = GOOD.replace(
            "<CODE>X01</CODE><KIND>A</KIND>",
            "<KIND>A</KIND><CODE>X01</CODE>",
        );
        assert!(!s.validate("DOC", &swapped).is_empty());
        assert!(has(&s.validate("DOC", "<OTHER/>"), "замість DOC"));
        assert!(has(&s.validate("DOC", "<DOC>"), "не розібрано"));
        assert!(has(&s.validate("NOPE", GOOD), "немає кореня"));
    }

    #[test]
    fn skeleton_has_required_parts_only() {
        let t = schema().skeleton("DOC").unwrap();
        assert!(t.starts_with("<?xml version=\"1.0\" encoding=\"windows-1251\"?>"));
        assert!(t.contains("<CODE>X01</CODE>"));
        assert!(t.contains("<KIND></KIND>"));
        assert!(t.contains("<SUM></SUM>"));
        assert!(t.contains("<P1></P1>"));
        assert!(!t.contains("<DATE"));
        assert!(!t.contains("<ROW"));
        assert!(!t.contains("<P2"));
        let errors = schema().validate("DOC", &t);
        assert!(has(&errors, "DOC/HEAD/KIND: «» немає в переліку"));
        assert!(has(&errors, "SUM: порожнє значення"));
        assert!(!has(&errors, "не вистачає"));
    }

    #[test]
    fn all_group_accepts_any_order() {
        let xsd = r#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema">
          <xs:element name="R">
            <xs:complexType>
              <xs:all>
                <xs:element name="A" type="xs:string"/>
                <xs:element name="B" type="xs:string" minOccurs="0"/>
              </xs:all>
            </xs:complexType>
          </xs:element>
        </xs:schema>"#;
        let s = parse_schema(xsd, &|_| None).unwrap();
        assert!(s.validate("R", "<R><B>1</B><A>2</A></R>").is_empty());
        assert!(s.validate("R", "<R><A>2</A></R>").is_empty());
        assert!(!s.validate("R", "<R><B>1</B></R>").is_empty());
        assert!(!s.validate("R", "<R><A>1</A><A>2</A></R>").is_empty());
    }
}
