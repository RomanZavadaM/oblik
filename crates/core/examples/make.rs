//! Пробні документи в КОПІЇ бази Oblik: `make копія.oblik ЗРАЗОК РРРР-ММ-ДД сума…`.
//! Для кожної суми записується копія зразка з однорядковою розшифровкою на цю суму.
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.len() < 4 {
        eprintln!("використання: make база зразок дата сума…");
        std::process::exit(2);
    }
    let c = oblik_storage::open(a[0].as_ref()).unwrap();
    let sample = match oblik_core::draft(&c, &a[1]) {
        Ok(sample) => sample,
        Err(e) => {
            println!("ПОМИЛКА: {e}");
            return;
        }
    };
    for amount in &a[3..] {
        let mut input = sample.clone();
        input.date = a[2].clone();
        // SCRATCH=1: документ без зразка, як створений у програмі з нуля
        if std::env::var_os("SCRATCH").is_some() {
            input.source.clear();
        }
        // у товарних документах рядків із сумою немає: копіюються як є
        if let Some(line) = input.lines.first().cloned() {
            input.lines = vec![line];
            input.lines[0].amount = amount.clone();
        }
        match oblik_core::save(&c, &input) {
            Ok(id) => println!("записано {id}"),
            Err(e) => println!("ПОМИЛКА: {e}"),
        }
    }
}
