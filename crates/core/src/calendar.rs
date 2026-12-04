//! Норма робочого часу за законом. Чиста логіка: дати та правила, без бази.
//!
//! Правила: п'ятиденний тиждень по 8 годин; святкові й неробочі дні (ст. 73 КЗпП),
//! перенесення вихідного зі свята (ст. 67), скорочення напередодні (ст. 53).
//! Під час воєнного стану ці норми не застосовуються (ст. 6 Закону № 2136-IX).

/// З якої дати свята під час воєнного стану є звичайними робочими днями.
pub const MARTIAL_FROM: &str = "2022-07-19";
/// Перелік свят нижче чинний з цього року.
pub const HOLIDAYS_SINCE: i32 = 2024;

/// Строк дії воєнного стану; `to` порожнє — триває.
#[derive(Debug, Clone)]
pub struct Martial {
    pub from: String,
    pub to: String,
}

impl Default for Martial {
    fn default() -> Self {
        Martial {
            from: MARTIAL_FROM.into(),
            to: String::new(),
        }
    }
}

impl Martial {
    pub(crate) fn covers(&self, date: &str) -> bool {
        !self.from.is_empty()
            && date >= self.from.as_str()
            && (self.to.is_empty() || date <= self.to.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Day {
    Work,
    /// Передсвятковий: на годину коротший.
    Short,
    Rest,
}

pub fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        4 | 6 | 9 | 11 => 30,
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        _ => 31,
    }
}

pub fn date(year: i32, month: u32, day: u32) -> String {
    format!("{year:04}-{month:02}-{day:02}")
}

/// 0 — понеділок.
pub(crate) fn weekday(year: i32, month: u32, day: u32) -> u32 {
    const SHIFT: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let y = if month < 3 { year - 1 } else { year };
    let sunday_first = (y + y / 4 - y / 100 + y / 400 + SHIFT[month as usize - 1] + day as i32) % 7;
    ((sunday_first + 6) % 7) as u32
}

fn next(year: i32, month: u32, day: u32) -> (i32, u32, u32) {
    if day < days_in_month(year, month) {
        (year, month, day + 1)
    } else if month < 12 {
        (year, month + 1, 1)
    } else {
        (year + 1, 1, 1)
    }
}

fn add(mut at: (i32, u32, u32), days: u32) -> (i32, u32, u32) {
    for _ in 0..days {
        at = next(at.0, at.1, at.2);
    }
    at
}

/// Великдень за юліанською пасхалією, дата за григоріанським календарем (1900–2099).
fn easter(year: i32) -> (i32, u32, u32) {
    let (a, b, c) = (year % 4, year % 7, year % 19);
    let d = (19 * c + 15) % 30;
    let e = (2 * a + 4 * b - d + 34) % 7;
    let month = (d + e + 114) / 31;
    let day = (d + e + 114) % 31 + 1;
    add((year, month as u32, day as u32), 13)
}

/// Святкові та неробочі дні року.
pub fn holidays(year: i32) -> Vec<(u32, u32)> {
    let mut out = vec![
        (1, 1),
        (3, 8),
        (5, 1),
        (5, 8),
        (6, 28),
        (7, 15),
        (8, 24),
        (10, 1),
        (12, 25),
    ];
    let e = easter(year);
    let trinity = add(e, 49);
    out.push((e.1, e.2));
    out.push((trinity.1, trinity.2));
    out.sort_unstable();
    out
}

/// Дні одного року.
fn year_days(year: i32, martial: &Martial) -> Vec<(u32, u32, Day)> {
    let holidays = holidays(year);
    let mut days = Vec::new();
    let mut at = (year, 1, 1);
    while at.0 == year {
        let (y, m, d) = at;
        let day = if weekday(y, m, d) >= 5 {
            Day::Rest
        } else {
            Day::Work
        };
        days.push((m, d, day));
        at = next(y, m, d);
    }
    let active =
        |(m, d): (u32, u32)| holidays.contains(&(m, d)) && !martial.covers(&date(year, m, d));
    // свято у вихідний переносить відпочинок на наступний робочий день
    let mut moved = 0;
    for day in days.iter_mut() {
        let holiday = active((day.0, day.1));
        if holiday && day.2 == Day::Rest {
            moved += 1;
        } else if holiday {
            day.2 = Day::Rest;
        } else if moved > 0 && day.2 == Day::Work {
            day.2 = Day::Rest;
            moved -= 1;
        }
    }
    // напередодні свята робочий день коротший
    for i in 0..days.len() {
        let tomorrow = match days.get(i + 1) {
            Some(&(m, d, _)) => active((m, d)),
            None => !martial.covers(&date(year + 1, 1, 1)),
        };
        if tomorrow && days[i].2 == Day::Work {
            days[i].2 = Day::Short;
        }
    }
    days
}

/// Дні місяця за законом. Для років, старших за чинний перелік свят, правил немає.
pub fn month(year: i32, month: u32, martial: &Martial) -> Option<Vec<Day>> {
    let first = date(year, month, 1);
    if year < HOLIDAYS_SINCE && !martial.covers(&first) {
        return None;
    }
    Some(
        year_days(year, martial)
            .into_iter()
            .filter(|d| d.0 == month)
            .map(|d| d.2)
            .collect(),
    )
}

/// (робочих днів, годин) серед днів з `from` по `to` включно (числа місяця).
pub fn worked(days: &[Day], from: u32, to: u32) -> (u32, u32) {
    days.iter()
        .enumerate()
        .filter(|(i, _)| (from..=to).contains(&(*i as u32 + 1)))
        .fold((0, 0), |(n, h), (_, day)| match day {
            Day::Work => (n + 1, h + 8),
            Day::Short => (n + 1, h + 7),
            Day::Rest => (n, h),
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn norm(year: i32, m: u32, martial: &Martial) -> (u32, u32) {
        worked(&month(year, m, martial).unwrap(), 1, 31)
    }

    fn peace() -> Martial {
        Martial {
            from: String::new(),
            to: String::new(),
        }
    }

    #[test]
    fn easter_dates() {
        assert_eq!(easter(2024), (2024, 5, 5));
        assert_eq!(easter(2025), (2025, 4, 20));
        assert_eq!(easter(2026), (2026, 4, 12));
        assert_eq!(easter(2027), (2027, 5, 2));
    }

    #[test]
    fn martial_law_keeps_all_weekdays() {
        let year: u32 = (1..=12).map(|m| norm(2026, m, &Martial::default()).0).sum();
        assert_eq!(year, 261);
        assert_eq!(norm(2026, 1, &Martial::default()), (22, 176));
    }

    #[test]
    fn peace_time_holidays_move_and_shorten() {
        // 1 січня 2026 — четвер, 31 грудня 2026 скорочений перед святом 1 січня
        assert_eq!(norm(2026, 1, &peace()).0, 21);
        // 8 березня 2026 — неділя, відпочинок переходить на понеділок
        let march = month(2026, 3, &peace()).unwrap();
        assert_eq!(march[8], Day::Rest);
        // напередодні — субота, тож скорочення немає
        assert_eq!(march[5], Day::Work);
        assert_eq!(norm(2026, 3, &peace()), (21, 168));
        // 24 грудня — четвер перед святом
        assert_eq!(month(2026, 12, &peace()).unwrap()[23], Day::Short);
        assert_eq!(month(2026, 12, &peace()).unwrap()[30], Day::Short);
    }

    #[test]
    fn after_martial_law_holidays_return() {
        let ended = Martial {
            from: MARTIAL_FROM.into(),
            to: "2026-06-30".into(),
        };
        assert_eq!(norm(2026, 5, &ended).0, 21);
        assert_eq!(norm(2026, 8, &ended).0, 20);
        assert!(month(2020, 1, &peace()).is_none());
    }
}
