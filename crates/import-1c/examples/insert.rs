//! Додає готовий запис (hex, разом з байтом «живий») у таблицю КОПІЇ файла `.1CD`:
//! `insert копія.1CD ТАБЛИЦЯ запис.hex`.
use oblik_import_1c::cd::Database;
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.len() != 3 {
        eprintln!("використання: insert файл таблиця запис.hex");
        std::process::exit(2);
    }
    let text = std::fs::read_to_string(&a[2]).unwrap();
    let text = text.trim();
    let record: Vec<u8> = (0..text.len() / 2)
        .map(|i| u8::from_str_radix(&text[i * 2..i * 2 + 2], 16).expect("hex"))
        .collect();
    let mut db = Database::open_rw(a[0].as_ref()).unwrap();
    let table = db
        .tables()
        .unwrap()
        .into_iter()
        .find(|t| t.name == a[1])
        .expect("такої таблиці немає");
    match db.insert_record(&table, &record) {
        Ok(number) => println!("додано запис {number}"),
        Err(e) => {
            println!("ПОМИЛКА: {e}");
            std::process::exit(1);
        }
    }
}
