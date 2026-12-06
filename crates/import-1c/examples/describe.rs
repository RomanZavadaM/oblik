//! Друкує опис однієї таблиці файла `.1CD` (структуру, без даних):
//! `describe файл.1CD ІмяТаблиці` (`*` — усі таблиці).
fn main() {
    let mut args = std::env::args().skip(1);
    let (Some(file), Some(name)) = (args.next(), args.next()) else {
        panic!("вкажіть файл і назву таблиці");
    };
    let mut db = oblik_import_1c::cd::Database::open(file.as_ref()).unwrap();
    for text in db.descriptions().unwrap() {
        if name == "*" || text.starts_with(&format!("{{\"{name}\"")) {
            println!("{text}");
        }
    }
}
