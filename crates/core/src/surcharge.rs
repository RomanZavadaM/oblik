//! Доплати за нічні, вечірні й надурочні години та надурочні при підсумованому обліку.
//!
//! Чисті обчислення без бази: суми — в копійках, час — у хвилинах.
//! Підстава: КЗпП ст. 106 (надурочні — не менш як у подвійному розмірі годинної ставки),
//! ст. 108 (нічні — підвищена оплата, не менш як 20 % ставки за годину), ст. 61
//! (підсумований облік). Вечірні години законом не доплачуються, лише за колективним
//! договором, тому за замовчуванням 0 %. Відсотки задаються в `Rates`, а не в коді розрахунку.

/// Відсотки до годинної ставки, у сотих частках відсотка (20 % = 2000).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rates {
    /// Доплата за годину нічного часу, % ставки.
    pub night: i64,
    /// Доплата за годину вечірнього часу, % ставки.
    pub evening: i64,
    /// Оплата надурочної години, % ставки (не менше 200).
    pub overtime: i64,
}

impl Default for Rates {
    fn default() -> Self {
        Rates {
            night: 2000,
            evening: 0,
            overtime: 20000,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Amounts {
    pub night: i64,
    pub evening: i64,
    pub overtime: i64,
}

impl Amounts {
    pub fn total(&self) -> i64 {
        self.night + self.evening + self.overtime
    }
}

/// `rate` — годинна ставка в копійках; `percent` — у сотих частках відсотка.
fn part(rate: i64, minutes: i64, percent: i64) -> i64 {
    (rate * minutes * percent + 300_000) / 600_000
}

impl Rates {
    /// Ставки, чинні на дату: з облікової політики, а де не задано — за законом.
    pub fn at(c: &oblik_storage::rusqlite::Connection, date: &str) -> oblik_storage::Result<Self> {
        let mut out = Rates::default();
        for (field, slot) in [
            ("night", &mut out.night),
            ("evening", &mut out.evening),
            ("overtime", &mut out.overtime),
        ] {
            let text = crate::policy::own_value(c, "extra_pay", "", field, date)?;
            if !text.is_empty() {
                *slot = crate::input::parse_scaled(&text, 2)?;
            }
        }
        Ok(out)
    }
}

/// Суми доплат. Надурочні оплачуються окремо від окладу, тому беруться повним відсотком;
/// нічні й вечірні — лише доплатою до оплати, що вже є в нарахуванні за час.
pub fn amounts(
    rate: i64,
    night: i64,
    evening: i64,
    overtime: i64,
    rates: &Rates,
) -> Result<Amounts, String> {
    if rates.overtime < 20000 {
        return Err("Надурочні оплачуються не менш як у подвійному розмірі (ст. 106 КЗпП).".into());
    }
    if rates.night < 2000 {
        return Err("Доплата за нічний час — не менш як 20 % ставки (ст. 108 КЗпП).".into());
    }
    Ok(Amounts {
        night: part(rate, night, rates.night),
        evening: part(rate, evening, rates.evening),
        overtime: part(rate, overtime, rates.overtime),
    })
}

/// Надурочні за обліковий період при підсумованому обліку: усе понад норму періоду.
/// Норма зменшується на дні, коли працівник був відсутній з поважних причин.
#[allow(dead_code)] // у табель ще не підключено: потрібен режим «підсумований облік»
pub fn period_overtime(norm: i64, absent: i64, worked: i64) -> i64 {
    (worked - (norm - absent).max(0)).max(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn night_is_surcharge_only() {
        // ставка 100,00 грн, 8 нічних годин, 20 % → 160,00 грн
        let a = amounts(10000, 480, 0, 0, &Rates::default()).unwrap();
        assert_eq!(a.night, 16000);
        assert_eq!(a.overtime, 0);
    }

    #[test]
    fn overtime_is_double() {
        let a = amounts(10000, 0, 0, 90, &Rates::default()).unwrap();
        assert_eq!(a.overtime, 30000);
        assert_eq!(a.total(), 30000);
    }

    #[test]
    fn rounds_to_kopeck() {
        // 1 хв при ставці 100,01: 10001*1*20/6000 = 33,34 → 33
        let a = amounts(10001, 1, 0, 0, &Rates::default()).unwrap();
        assert_eq!(a.night, 33);
    }

    #[test]
    fn evening_off_by_default() {
        let a = amounts(10000, 0, 240, 0, &Rates::default()).unwrap();
        assert_eq!(a.evening, 0);
        let r = Rates {
            evening: 1000,
            ..Rates::default()
        };
        assert_eq!(amounts(10000, 0, 240, 0, &r).unwrap().evening, 4000);
    }

    #[test]
    fn rates_below_law_are_refused() {
        let low = Rates {
            overtime: 15000,
            ..Rates::default()
        };
        assert!(amounts(10000, 0, 0, 60, &low).is_err());
        let low = Rates {
            night: 1000,
            ..Rates::default()
        };
        assert!(amounts(10000, 60, 0, 0, &low).is_err());
    }

    #[test]
    fn summed_period_overtime() {
        // норма 480 год за квартал, відпрацьовано 500 → 20 надурочних
        assert_eq!(period_overtime(480 * 60, 0, 500 * 60), 20 * 60);
        // 10 год відсутності зменшують норму
        assert_eq!(period_overtime(480 * 60, 10 * 60, 475 * 60), 5 * 60);
        // недопрацювання надурочних не дає
        assert_eq!(period_overtime(480 * 60, 0, 400 * 60), 0);
    }
}
