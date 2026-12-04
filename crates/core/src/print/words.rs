//! Числа, суми й дати словами для друкованих форм.

const ONES: [&str; 20] = [
    "",
    "один",
    "два",
    "три",
    "чотири",
    "п'ять",
    "шість",
    "сім",
    "вісім",
    "дев'ять",
    "десять",
    "одинадцять",
    "дванадцять",
    "тринадцять",
    "чотирнадцять",
    "п'ятнадцять",
    "шістнадцять",
    "сімнадцять",
    "вісімнадцять",
    "дев'ятнадцять",
];
const TENS: [&str; 10] = [
    "",
    "",
    "двадцять",
    "тридцять",
    "сорок",
    "п'ятдесят",
    "шістдесят",
    "сімдесят",
    "вісімдесят",
    "дев'яносто",
];
const HUNDREDS: [&str; 10] = [
    "",
    "сто",
    "двісті",
    "триста",
    "чотириста",
    "п'ятсот",
    "шістсот",
    "сімсот",
    "вісімсот",
    "дев'ятсот",
];
const MONTHS: [&str; 12] = [
    "січня",
    "лютого",
    "березня",
    "квітня",
    "травня",
    "червня",
    "липня",
    "серпня",
    "вересня",
    "жовтня",
    "листопада",
    "грудня",
];
const MONTH_NAMES: [&str; 12] = [
    "Січень",
    "Лютий",
    "Березень",
    "Квітень",
    "Травень",
    "Червень",
    "Липень",
    "Серпень",
    "Вересень",
    "Жовтень",
    "Листопад",
    "Грудень",
];

/// Форма слова за числом: 1 гривня, 2 гривні, 5 гривень.
fn form(n: u64, forms: [&str; 3]) -> &str {
    match (n % 100, n % 10) {
        (11..=14, _) => forms[2],
        (_, 1) => forms[0],
        (_, 2..=4) => forms[1],
        _ => forms[2],
    }
}

fn triple(n: u64, feminine: bool, out: &mut Vec<&'static str>) {
    out.push(HUNDREDS[(n / 100) as usize]);
    let mut rest = n % 100;
    if rest >= 20 {
        out.push(TENS[(rest / 10) as usize]);
        rest %= 10;
    }
    out.push(match (rest, feminine) {
        (1, true) => "одна",
        (2, true) => "дві",
        _ => ONES[rest as usize],
    });
}

/// Ціле число словами; `feminine` — рід того, що лічимо.
pub fn number(n: u64, feminine: bool) -> String {
    if n == 0 {
        return "нуль".into();
    }
    let mut out = Vec::new();
    let groups: [(u64, bool, [&str; 3]); 3] = [
        (1_000_000_000, false, ["мільярд", "мільярди", "мільярдів"]),
        (1_000_000, false, ["мільйон", "мільйони", "мільйонів"]),
        (1_000, true, ["тисяча", "тисячі", "тисяч"]),
    ];
    for (unit, gender, forms) in groups {
        let count = n / unit % 1000;
        if count > 0 {
            triple(count, gender, &mut out);
            out.push(form(count, forms));
        }
    }
    triple(n % 1000, feminine, &mut out);
    out.retain(|w| !w.is_empty());
    out.join(" ")
}

fn capital(text: String) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => text,
    }
}

/// Сума в гривнях словами; копійки цифрами.
pub fn hryvnias(kopecks: i64) -> String {
    let abs = kopecks.unsigned_abs();
    let (whole, rest) = (abs / 100, abs % 100);
    let sign = if kopecks < 0 { "мінус " } else { "" };
    capital(format!(
        "{sign}{} {} {rest:02} {}",
        number(whole, true),
        form(whole, ["гривня", "гривні", "гривень"]),
        form(rest, ["копійка", "копійки", "копійок"]),
    ))
}

fn parts(date: &str) -> Option<(&str, usize, &str)> {
    let month: usize = date.get(5..7)?.parse().ok()?;
    (1..=12)
        .contains(&month)
        .then_some((date.get(0..4)?, month, date.get(8..10)?))
}

/// `04 грудня 2026 р.`
pub fn date(value: &str) -> String {
    parts(value).map_or_else(String::new, |(y, m, d)| {
        format!("{d} {} {y} р.", MONTHS[m - 1])
    })
}

/// `Грудень 2026 р.`
pub fn month(value: &str) -> String {
    parts(value).map_or_else(String::new, |(y, m, _)| {
        format!("{} {y} р.", MONTH_NAMES[m - 1])
    })
}
