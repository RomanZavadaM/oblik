//! Переносить документи, введені в Oblik, у КОПІЮ файла `.1CD`:
//! `export копія.1CD база.oblik`.
//! `export копія.1CD база.oblik check Document170 2000` — самоперевірка кодування без запису.
use oblik_import_1c::cd::Database;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.len() != 2 && a.len() != 5 {
        eprintln!("використання: export файл.1CD база.oblik [check ТАБЛИЦЯ кількість]");
        std::process::exit(2);
    }
    let base = oblik_storage::open(a[1].as_ref()).unwrap();
    if a.len() == 5 {
        let mut db = Database::open(a[0].as_ref()).unwrap();
        let (checked, changed) = db
            .check_export(&base, &a[3], a[4].parse().unwrap())
            .unwrap();
        println!(
            "перевірено рядків: {checked}; полів зі змінами: {}",
            changed.len()
        );
        for (field, count) in changed {
            println!("  {field}: {count}");
        }
        return;
    }
    let mut db = Database::open_rw(a[0].as_ref()).unwrap();
    for moved in db.export_documents(&base).unwrap() {
        match moved.result {
            Ok(rows) => println!("{}: перенесено, рядків {rows}", moved.number),
            Err(e) => println!("{}: пропущено — {e}", moved.number),
        }
    }
}
