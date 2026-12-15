//! Чернетка XML для M.E.Doc: головна форма J0500111 і додаток 1 J0510111 (розрахунок за місяць з липня 2026).
//! Порядок елементів узято зі схем XSD M.E.Doc. Лише звичайний роботодавець; випадки, відповідність яких
//! рядкам головної форми не підтверджено перевіркою M.E.Doc, вимагають явного дозволу в реквізитах.
use crate::esv_review::{amount_scale, exact, incomplete, label, person_card};
use crate::salary::{parse_month, rescale, Src};
use oblik_storage::rusqlite::{types::Value, Connection};
use oblik_storage::{Error, Result};
use serde::Deserialize;

/// Реквізити підприємства й підписанта: у базі їх немає, вводить користувач.
#[derive(Debug, Deserialize)]
pub struct XmlHeader {
    pub tin: String,
    pub name: String,
    pub c_reg: u32,
    pub c_raj: u32,
    pub c_sti: u32,
    pub fill_date: String,
    pub boss_tin: String,
    pub boss_name: String,
    pub katottg: String,
    pub address: String,
    pub zip: String,
    pub sti_name: String,
    pub kved: String,
    /// Випадки, перевірені в M.E.Doc: `sick`, `disabled`, `sick-disabled`.
    #[serde(default)]
    pub verified_cases: Vec<String>,
}

pub struct XmlFile {
    pub name: String,
    pub bytes: Vec<u8>,
}

struct Line {
    name: String,
    tin: String,
    sick: bool,
    disabled: bool,
    typ: i64,
    accrued: i64,
    base: i64,
    extra: i64,
    esv: i64,
}

/// Елементи тіла головної форми, які ми заповнюємо, у порядку схеми J0500111.
const MAIN_ORDER: [&str; 28] = [
    "HZ", "HZY", "HZM", "HNUM", "HNAME", "HTIN", "HKATOTTG", "HLOC", "HZIP", "HSTI", "R061G3",
    "R061G4", "HKVED", "R081G3", "R091G3", "R092G3", "R0101G3", "R01011G3", "R0102G3", "R01021G3",
    "R01025G3", "R0103G3", "R01031G3", "R01035G3", "R0107G3", "HFILL", "HKBOS", "HBOS",
];

/// Елементи тіла додатка 1, які ми заповнюємо, у порядку схеми J0510111.
const D1_ORDER: [&str; 29] = [
    "HZ",
    "HZY",
    "HZM",
    "HNAME",
    "HTIN",
    "T1RXXXXG5",
    "T1RXXXXG7S",
    "T1RXXXXG8",
    "T1RXXXXG9",
    "T1RXXXXG101",
    "T1RXXXXG102",
    "T1RXXXXG111S",
    "T1RXXXXG112S",
    "T1RXXXXG113S",
    "T1RXXXXG14",
    "T1RXXXXG16",
    "T1RXXXXG17",
    "T1RXXXXG18",
    "T1RXXXXG20",
    "T1RXXXXG21",
    "T1RXXXXG22",
    "T1RXXXXG23",
    "T1RXXXXG26",
    "R01G16",
    "R01G17",
    "R01G18",
    "R01G20",
    "HFILL",
    "HKBOS",
];

enum Val {
    One(String),
    Col(Vec<String>),
}

fn money(kopecks: i64) -> String {
    let sign = if kopecks < 0 { "-" } else { "" };
    let abs = kopecks.unsigned_abs();
    format!("{sign}{}.{:02}", abs / 100, abs % 100)
}

/// ДД ММ РРРР без розділювачів з дати РРРР-ММ-ДД.
fn date8(iso: &str) -> Result<String> {
    let parts: Vec<&str> = iso.split('-').collect();
    match parts.as_slice() {
        [y, m, d] if y.len() == 4 && m.len() == 2 && d.len() == 2 => Ok(format!("{d}{m}{y}")),
        _ => Err(Error("Вкажіть дату подання як РРРР-ММ-ДД.".into())),
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Символ у кодуванні windows-1251; те, чого в ньому немає, стає «?».
fn cp1251(text: &str) -> Vec<u8> {
    text.chars()
        .map(|ch| match ch {
            '\u{0}'..='\u{7f}' => ch as u8,
            '\u{410}'..='\u{44f}' => (ch as u32 - 0x410 + 0xC0) as u8,
            '\u{401}' => 0xA8,
            '\u{451}' => 0xB8,
            '\u{404}' => 0xAA,
            '\u{454}' => 0xBA,
            '\u{406}' => 0xB2,
            '\u{456}' => 0xB3,
            '\u{407}' => 0xAF,
            '\u{457}' => 0xBF,
            '\u{490}' => 0xA5,
            '\u{491}' => 0xB4,
            '\u{2019}' | '\u{2bc}' => 0x92,
            '\u{2116}' => 0xB9,
            '\u{a0}' => 0xA0,
            _ => b'?',
        })
        .collect()
}

fn worked(line: &Line, days: i64) -> String {
    let value = if line.typ == 1 { days } else { 0 };
    value.to_string()
}

/// Службова частина файлу: однакова для головної форми й додатка, різниться лише підтип документа.
fn head(header: &XmlHeader, sub: &str, year: &str, mon: u32) -> Vec<(&'static str, String)> {
    vec![
        ("TIN", header.tin.clone()),
        ("C_DOC", "J05".into()),
        ("C_DOC_SUB", sub.into()),
        ("C_DOC_VER", "11".into()),
        ("C_DOC_TYPE", "0".into()),
        ("C_DOC_CNT", "1".into()),
        ("C_REG", header.c_reg.to_string()),
        ("C_RAJ", header.c_raj.to_string()),
        ("PERIOD_MONTH", mon.to_string()),
        ("PERIOD_TYPE", "1".into()),
        ("PERIOD_YEAR", year.into()),
        ("C_STI_ORIG", header.c_sti.to_string()),
        ("C_DOC_STAN", "1".into()),
        ("D_FILL", date8(&header.fill_date).unwrap_or_default()),
    ]
}

fn render(code: &str, head: &[(&str, String)], order: &[&str], values: &[(&str, Val)]) -> Vec<u8> {
    let mut text = String::from("<?xml version=\"1.0\" encoding=\"windows-1251\"?>\n");
    text.push_str(&format!(
        "<DECLAR xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xsi:noNamespaceSchemaLocation=\"{code}.xsd\">\n<DECLARHEAD>\n"
    ));
    for (tag, value) in head {
        text.push_str(&format!("<{tag}>{}</{tag}>\n", escape(value)));
    }
    text.push_str("</DECLARHEAD>\n<DECLARBODY>\n");
    for tag in order {
        match values.iter().find(|(name, _)| name == tag) {
            Some((_, Val::One(value))) => {
                text.push_str(&format!("<{tag}>{}</{tag}>\n", escape(value)));
            }
            Some((_, Val::Col(items))) => {
                for (i, value) in items.iter().enumerate() {
                    text.push_str(&format!(
                        "<{tag} ROWNUM=\"{}\">{}</{tag}>\n",
                        i + 1,
                        escape(value)
                    ));
                }
            }
            None => {}
        }
    }
    text.push_str("</DECLARBODY>\n</DECLAR>\n");
    cp1251(&text)
}

/// Рядки додатка 1: основна зарплата й лікарняні окремо, звичайні й особи з інвалідністю,
/// доплата до мінімального внеску — окремим рядком типу 13.
fn lines(c: &Connection, month: &str) -> Result<Vec<Line>> {
    let m = parse_month(month)?;
    let src = Src::open(c, "ЕСВПоСотрудникам", Some("Регістр накопичення"))?;
    let t = &src.t;
    let required = [
        "Period",
        "Active",
        "ФизическоеЛицо",
        "ВидЕСВ",
        "КатегорияЕСВ",
        "СтатьяНалоговойДекларации",
        "База",
        "БазаВзноса",
        "БазаДоначисление",
        "РезультатДоначисление",
        "Сумма",
    ];
    let Some(own) = amount_scale(&src) else {
        return Err(incomplete());
    };
    if required.iter().any(|name| t.column(name).is_none()) || !exact(&src, &required[6..]) {
        return Err(incomplete());
    }
    let [period, active, who, kind, cat, art, accrued, base, extra, extra_esv, amount] =
        required.map(|name| t.sql(name));
    let sql = format!(
        "SELECT {who}, {kind}, {cat}, {art}, coalesce(sum({accrued}),0), coalesce(sum({base}),0),
                coalesce(sum({extra}),0), coalesce(sum({amount}),0), coalesce(sum({extra_esv}),0)
         FROM t{} WHERE {active}=1 AND substr({period},1,10) BETWEEN ?1 AND ?2 GROUP BY 1,2,3,4",
        t.id
    );
    let mut statement = c.prepare(&sql)?;
    let mut found = statement.query([m.first, m.last])?;
    let mut out = Vec::new();
    while let Some(r) = found.next()? {
        let person: Value = r.get(0)?;
        let (card_name, tin) = match &person {
            Value::Blob(id) => person_card(c, id)?,
            _ => (String::new(), String::new()),
        };
        let name = if card_name.is_empty() {
            label(c, person)?
        } else {
            card_name
        };
        let kind_text = label(c, r.get(1)?)?;
        let cat_text = label(c, r.get(2)?)?;
        let art_text = label(c, r.get(3)?)?;
        let (accrued, base, extra): (i64, i64, i64) = (r.get(4)?, r.get(5)?, r.get(6)?);
        let esv = rescale(r.get::<_, i64>(7)?, own, 2);
        let esv_extra: i64 = r.get(8)?;
        let sick = kind_text.starts_with("Лікарн");
        let disabled = cat_text.to_lowercase().contains("інвалід") || art_text.contains("8,41");
        let line = |typ, accrued, base, extra, esv| Line {
            name: name.clone(),
            tin: tin.clone(),
            sick,
            disabled,
            typ,
            accrued,
            base,
            extra,
            esv,
        };
        out.push(line(1, accrued, base - extra, 0, esv - esv_extra));
        if extra != 0 {
            out.push(line(13, 0, 0, extra, esv_extra));
        }
    }
    out.sort_by_cached_key(|l| (l.name.clone(), l.tin.clone(), l.sick, l.typ));
    Ok(out)
}

/// Код застрахованої особи (графа 8 додатка 1) за інструкцією dtkt.ua; 29 і 36 не перевірено в M.E.Doc.
fn insured_code(line: &Line) -> i64 {
    match (line.sick, line.disabled) {
        (false, false) => 1,
        (false, true) => 2,
        (true, false) => 29,
        (true, true) => 36,
    }
}

fn check_supported(lines: &[Line], header: &XmlHeader) -> Result<()> {
    for line in lines {
        let case = match (line.sick, line.disabled) {
            (false, false) => continue,
            (false, true) => "disabled",
            (true, false) => "sick",
            (true, true) => "sick-disabled",
        };
        if !header.verified_cases.iter().any(|v| v == case) {
            return Err(Error(format!(
                "Випадок «{case}» ще не підтверджено перевіркою M.E.Doc: лікарняні й особи з інвалідністю."
            )));
        }
    }
    Ok(())
}

fn check_header(header: &XmlHeader) -> Result<()> {
    let texts = [
        &header.tin,
        &header.name,
        &header.boss_tin,
        &header.boss_name,
        &header.katottg,
        &header.address,
        &header.zip,
        &header.sti_name,
        &header.kved,
    ];
    if texts.iter().any(|t| t.trim().is_empty()) {
        return Err(Error("Заповніть реквізити підприємства для XML.".into()));
    }
    Ok(())
}

/// Головна форма й додаток 1 за місяць: два файли з іменами за правилами ДПС.
pub fn esv_xml(c: &Connection, month: &str, header_json: &str) -> Result<Vec<XmlFile>> {
    let header: XmlHeader = serde_json::from_str(header_json)
        .map_err(|_| Error("Заповніть реквізити підприємства для XML.".into()))?;
    check_header(&header)?;
    let m = parse_month(month)?;
    let year = m.first[..4].to_string();
    let mon: u32 = m.first[5..7].parse().unwrap_or(0);
    let data = lines(c, month)?;
    if data.is_empty() {
        return Err(Error("За цей місяць немає активних записів ЄСВ.".into()));
    }
    check_supported(&data, &header)?;
    let days = i64::from(m.last[8..10].parse::<u32>().unwrap_or(30));
    let fill = date8(&header.fill_date)?;
    let sum = |f: &dyn Fn(&Line) -> i64| data.iter().map(f).sum::<i64>();
    let (accrued, base, extra) = (sum(&|l| l.accrued), sum(&|l| l.base), sum(&|l| l.extra));
    let esv = sum(&|l| l.esv);
    let esv_extra: i64 = data.iter().filter(|l| l.typ == 13).map(|l| l.esv).sum();
    let mut people: Vec<(&str, &str)> = data
        .iter()
        .map(|l| (l.tin.as_str(), l.name.as_str()))
        .collect();
    people.sort_unstable();
    people.dedup();
    let one = Val::One;
    let col = |f: &dyn Fn(&Line) -> String| Val::Col(data.iter().map(f).collect());
    let part = |l: &Line, i: usize| l.name.split_whitespace().nth(i).unwrap_or("").to_string();
    let rest = |l: &Line| {
        l.name
            .split_whitespace()
            .skip(2)
            .collect::<Vec<_>>()
            .join(" ")
    };
    let mut main_values = vec![
        ("HZ", one("1".into())),
        ("HZY", one(year.clone())),
        ("HZM", one(mon.to_string())),
        ("HNUM", one("1".into())),
        ("HNAME", one(header.name.clone())),
        ("HTIN", one(header.tin.clone())),
        ("HKATOTTG", one(header.katottg.clone())),
        ("HLOC", one(header.address.clone())),
        ("HZIP", one(header.zip.clone())),
        ("HSTI", one(header.sti_name.clone())),
        ("R061G3", one("1".into())),
        ("R061G4", one("1".into())),
        ("HKVED", one(header.kved.clone())),
        ("R081G3", one("1".into())),
        ("R091G3", one(people.len().to_string())),
        ("R092G3", one(people.len().to_string())),
        ("R0101G3", one(money(accrued))),
        ("R01011G3", one(money(accrued))),
        ("R0102G3", one(money(base + extra))),
        ("R01021G3", one(money(base))),
        ("R0103G3", one(money(esv))),
        ("R01031G3", one(money(esv - esv_extra))),
        ("R0107G3", one(money(esv))),
        ("HFILL", one(fill.clone())),
        ("HKBOS", one(header.boss_tin.clone())),
        ("HBOS", one(header.boss_name.clone())),
    ];
    if extra != 0 {
        main_values.push(("R01025G3", one(money(extra))));
        main_values.push(("R01035G3", one(money(esv_extra))));
    }
    let d1_values = vec![
        ("HZ", one("1".into())),
        ("HZY", one(year.clone())),
        ("HZM", one(mon.to_string())),
        ("HNAME", one(header.name.clone())),
        ("HTIN", one(header.tin.clone())),
        ("T1RXXXXG5", col(&|_| "1".into())),
        ("T1RXXXXG7S", col(&|l| l.tin.clone())),
        ("T1RXXXXG8", col(&|l| insured_code(l).to_string())),
        ("T1RXXXXG9", col(&|l| l.typ.to_string())),
        ("T1RXXXXG101", col(&|_| mon.to_string())),
        ("T1RXXXXG102", col(&|_| year.clone())),
        ("T1RXXXXG111S", col(&|l| part(l, 0))),
        ("T1RXXXXG112S", col(&|l| part(l, 1))),
        ("T1RXXXXG113S", col(&rest)),
        ("T1RXXXXG14", col(&|l| worked(l, days))),
        ("T1RXXXXG16", col(&|l| money(l.accrued))),
        ("T1RXXXXG17", col(&|l| money(l.base))),
        ("T1RXXXXG18", col(&|l| money(l.extra))),
        ("T1RXXXXG20", col(&|l| money(l.esv))),
        ("T1RXXXXG21", col(&|_| "1".into())),
        ("T1RXXXXG22", col(&|_| "0".into())),
        ("T1RXXXXG23", col(&|_| "0".into())),
        ("T1RXXXXG26", col(&|_| "0".into())),
        ("R01G16", one(money(accrued))),
        ("R01G17", one(money(base))),
        ("R01G18", one(money(extra))),
        ("R01G20", one(money(esv))),
        ("HFILL", one(fill)),
        ("HKBOS", one(header.boss_tin.clone())),
        ("HBOS", one(header.boss_name.clone())),
    ];
    let name = |code: &str| {
        format!(
            "{dpi:04}{tin:0>10}{code}10000000011{mon:02}{year}{dpi:04}.xml",
            dpi = header.c_sti,
            tin = header.tin
        )
    };
    Ok(vec![
        XmlFile {
            name: name("J0500111"),
            bytes: render(
                "J0500111",
                &head(&header, "001", &year, mon),
                &MAIN_ORDER,
                &main_values,
            ),
        },
        XmlFile {
            name: name("J0510111"),
            bytes: render(
                "J0510111",
                &head(&header, "101", &year, mon),
                &D1_ORDER,
                &d1_values,
            ),
        },
    ])
}
