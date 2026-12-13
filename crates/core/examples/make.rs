//! Пробні документи лише в копії: make копія.oblik зразок дата сума…
//! SCRATCH=1 використовує тільки параметри проводки, організацію, валюту й операцію.
use std::process::ExitCode;

fn main() -> ExitCode {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.len() < 4 {
        eprintln!("використання: make база зразок дата сума…");
        return ExitCode::from(2);
    }
    let scratch = match std::env::var("SCRATCH").as_deref() {
        Ok("1") => true,
        Ok("0") | Err(std::env::VarError::NotPresent) => false,
        _ => {
            eprintln!("SCRATCH має дорівнювати 0 або 1");
            return ExitCode::from(2);
        }
    };
    let c = match oblik_storage::open(a[0].as_ref()) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("ПОМИЛКА: {e}");
            return ExitCode::FAILURE;
        }
    };
    let sample = match oblik_core::draft(&c, &a[1]) {
        Ok(sample) => sample,
        Err(e) => {
            eprintln!("ПОМИЛКА: {e}");
            return ExitCode::FAILURE;
        }
    };
    let mut input = if scratch {
        let mut new = match oblik_core::blank(&c, &sample.form, &sample.operation) {
            Ok(new) => new,
            Err(e) => {
                eprintln!("ПОМИЛКА: {e}");
                return ExitCode::FAILURE;
            }
        };
        let (Some(line), Some(target)) = (sample.lines.first(), new.lines.first_mut()) else {
            eprintln!("SCRATCH=1 потребує документа з рядком проводки");
            return ExitCode::FAILURE;
        };
        new.organization = sample.organization;
        new.currency = sample.currency;
        target.dt = line.dt.clone();
        target.ct = line.ct.clone();
        target.income = line.income.clone();
        new
    } else {
        sample
    };
    input.date = a[2].clone();
    input.lines.truncate(1);
    for amount in &a[3..] {
        if let Some(line) = input.lines.first_mut() {
            line.amount = amount.clone();
        }
        match oblik_core::save(&c, &input) {
            Ok(id) => println!("записано {id}"),
            Err(e) => {
                eprintln!("ПОМИЛКА: {e}");
                return ExitCode::FAILURE;
            }
        }
    }
    ExitCode::SUCCESS
}
