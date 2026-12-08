//! Перевірка касової книги на копії бази: `cashbook база.oblik з по`.
//! Друкує лише дату, номер аркуша, обороти й залишки — без прізвищ.
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.len() != 3 {
        eprintln!("використання: cashbook база з по");
        std::process::exit(2);
    }
    let c = oblik_storage::open(a[0].as_ref()).unwrap();
    for day in oblik_core::cash_days(&c, &a[1], &a[2]).unwrap() {
        println!(
            "{} {} {} {} {} {} {}",
            day.date,
            day.sheet,
            day.opening,
            day.income,
            day.expense,
            day.closing,
            day.lines.len()
        );
    }
}
