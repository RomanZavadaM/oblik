//! Лише читання. Перевірка таблиць та індексів копії без виведення даних документів.
use oblik_import_1c::cd::Database;
use std::io;

fn main() -> io::Result<()> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() != 1 {
        eprintln!("використання: verify копія.1CD");
        std::process::exit(2);
    }
    let mut db = Database::open(args[0].as_ref())?;
    let tables = db.tables()?;
    let mut records = 0;
    let mut errors = 0;
    for table in &tables {
        match db.verify_table(table) {
            Ok(count) => records += count,
            Err(e) => {
                errors += 1;
                eprintln!("{}: {e}", table.name);
            }
        }
    }
    println!("таблиць {}, перевірено записів {records}", tables.len());
    if errors != 0 {
        let message = format!("таблиць із зауваженнями: {errors}");
        return Err(io::Error::other(message));
    }
    Ok(())
}
