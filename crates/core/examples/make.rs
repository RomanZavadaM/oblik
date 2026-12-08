//! Пробні документи в КОПІЇ бази Oblik: `make копія.oblik ЗРАЗОК РРРР-ММ-ДД сума…`.
//! Для кожної суми записується копія зразка з однорядковою розшифровкою на цю суму.
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.len() < 4 {
        eprintln!("використання: make база зразок дата сума…");
        std::process::exit(2);
    }
    let c = oblik_storage::open(a[0].as_ref()).unwrap();
    let sample = oblik_core::draft(&c, &a[1]).unwrap();
    for amount in &a[3..] {
        let mut input = sample.clone();
        input.date = a[2].clone();
        input.lines.truncate(1);
        input.lines[0].amount = amount.clone();
        match oblik_core::save(&c, &input) {
            Ok(id) => println!("записано {id}"),
            Err(e) => println!("ПОМИЛКА: {e}"),
        }
    }
}
