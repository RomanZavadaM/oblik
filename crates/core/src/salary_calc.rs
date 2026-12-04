//! Арифметика заробітної плати. Суми в копійках, ставки в десятитисячних частках.
//! Самі ставки й пороги сюди передаються з бази: у коді їх немає.

/// `a * b / c` з округленням половини від нуля.
pub fn ratio(a: i64, b: i64, c: i64) -> i64 {
    if c == 0 {
        return 0;
    }
    let n = i128::from(a) * i128::from(b);
    let d = i128::from(c);
    let half = d.abs() / 2;
    let sign = if (n < 0) == (d < 0) { 1 } else { -1 };
    (sign * ((n.abs() + half) / d.abs())) as i64
}

/// Сума за ставкою (1800 = 18 %).
pub fn percent(amount: i64, rate: i64) -> i64 {
    ratio(amount, rate, 10_000)
}

/// Спосіб розрахунку нарахування.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Method {
    /// Місячна ставка пропорційно відпрацьованим дням.
    Monthly,
    /// Те саме за годинами.
    MonthlyHours,
    Daily,
    Hourly,
    /// Сума, введена людиною.
    Fixed,
}

/// Відпрацьовано та норма місяця.
#[derive(Debug, Clone, Copy, Default)]
pub struct Time {
    pub days: i64,
    pub hours: i64,
    pub norm_days: i64,
    pub norm_hours: i64,
}

/// `size` — у копійках (для денної та годинної ставки — за одиницю).
pub fn accrual(method: Method, size: i64, time: Time) -> i64 {
    match method {
        Method::Monthly => ratio(size, time.days, time.norm_days),
        Method::MonthlyHours => ratio(size, time.hours, time.norm_hours),
        Method::Daily => size * time.days,
        Method::Hourly => size * time.hours,
        Method::Fixed => size,
    }
}

/// Податкова соціальна пільга: застосовується, якщо дохід не перевищує поріг.
/// `living` — прожитковий мінімум, `share` — частка пільги, `factor` — множник виду (у сотих).
pub fn benefit(
    income: i64,
    count: i64,
    threshold: i64,
    living: i64,
    share: i64,
    factor: i64,
) -> i64 {
    let count = count.max(1);
    if income > threshold * count {
        return 0;
    }
    ratio(percent(living, share), factor, 100) * count
}

/// Податок з доходу за місяць наростаючим підсумком: від усього доходу місяця
/// віднімається вже нараховане.
pub fn tax(income_before: i64, income: i64, benefit: i64, rate: i64, tax_before: i64) -> i64 {
    let base = (income_before + income - benefit).max(0);
    percent(base, rate) - tax_before
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Esv {
    /// Дохід цього документа в межах максимальної бази.
    pub income: i64,
    /// Донарахування бази до мінімальної (від’ємне — зняття раніше донарахованого).
    pub top_up: i64,
    /// База внеску разом з донарахованою.
    pub base: i64,
    /// Внесок разом з донарахованим.
    pub amount: i64,
    pub top_up_amount: i64,
}

/// ЄСВ за людину за місяць: максимум і мінімум рахуються разом з уже нарахованим.
/// `minimum` = 0 — мінімальна база не застосовується.
pub fn esv(
    income: i64,
    income_before: i64,
    top_up_before: i64,
    maximum: i64,
    minimum: i64,
    rate: i64,
) -> Esv {
    let room = if maximum > 0 {
        (maximum - income_before).max(0)
    } else {
        i64::MAX
    };
    let income = income.min(room);
    let total = income_before + income;
    let top_up = if minimum > 0 && total > 0 {
        (minimum - total).max(0) - top_up_before
    } else {
        0
    };
    let top_up_amount = percent(top_up, rate);
    Esv {
        income,
        top_up,
        base: income + top_up,
        amount: percent(income, rate) + top_up_amount,
        top_up_amount,
    }
}

/// Ділить суму пропорційно вагам; копійки залишку дістає остання ненульова частина.
pub fn split(amount: i64, weights: &[i64]) -> Vec<i64> {
    let total: i64 = weights.iter().sum();
    let mut out: Vec<i64> = weights.iter().map(|w| ratio(amount, *w, total)).collect();
    let rest = amount - out.iter().sum::<i64>();
    if let Some(i) = weights.iter().rposition(|w| *w != 0) {
        out[i] += rest;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounding_and_accruals() {
        assert_eq!(ratio(1, 1, 2), 1);
        assert_eq!(ratio(-1, 1, 2), -1);
        let time = Time {
            days: 20,
            hours: 160,
            norm_days: 21,
            norm_hours: 168,
        };
        assert_eq!(accrual(Method::Monthly, 900_000, time), 857_143);
        assert_eq!(accrual(Method::Daily, 50_000, time), 1_000_000);
        assert_eq!(accrual(Method::Fixed, 12_345, time), 12_345);
    }

    #[test]
    fn tax_is_cumulative() {
        // 10 000 + 5 000 за місяць дають той самий податок, що 15 000 разом
        let first = tax(0, 1_000_000, 0, 1800, 0);
        let second = tax(1_000_000, 500_000, 0, 1800, first);
        assert_eq!(first + second, tax(0, 1_500_000, 0, 1800, 0));
        assert_eq!(benefit(400_000, 0, 466_000, 332_800, 5000, 100), 166_400);
        assert_eq!(benefit(500_000, 1, 466_000, 332_800, 5000, 100), 0);
        assert_eq!(benefit(900_000, 2, 466_000, 332_800, 5000, 100), 332_800);
    }

    #[test]
    fn esv_limits() {
        let low = esv(500_000, 0, 0, 17_294_000, 864_700, 2200);
        assert_eq!(
            (low.income, low.top_up, low.base),
            (500_000, 364_700, 864_700)
        );
        assert_eq!(low.amount, 110_000 + 80_234);
        let high = esv(10_000_000, 10_000_000, 0, 17_294_000, 864_700, 2200);
        assert_eq!((high.income, high.top_up), (7_294_000, 0));
        // друга виплата знімає донараховане раніше
        let second = esv(900_000, 500_000, 364_700, 0, 864_700, 2200);
        assert_eq!(second.top_up, -364_700);
        assert_eq!(low.amount + second.amount, 308_000);
        assert_eq!(split(100, &[1, 1, 1]), vec![33, 33, 34]);
    }
}
