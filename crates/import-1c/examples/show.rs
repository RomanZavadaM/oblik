//! Показує записи таблиці копії `.1CD`: сирі значення полів (hex, `-` — NULL):
//! `show файл.1CD ТАБЛИЦЯ ПОЛЕ,ПОЛЕ,… [ПОЛЕ=hex …]` (виводяться лише записи,
//! що збігаються з усіма умовами). Файл відкривається тільки для читання.
use oblik_import_1c::cd::{raw, Database};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.len() < 3 {
        eprintln!("використання: show файл таблиця поле,поле [поле=hex]");
        std::process::exit(2);
    }
    let mut db = Database::open(a[0].as_ref()).unwrap();
    let table = db
        .tables()
        .unwrap()
        .into_iter()
        .find(|t| t.name == a[1])
        .expect("такої таблиці немає");
    let find = |n: &str| {
        table
            .fields
            .iter()
            .find(|f| f.name == n)
            .expect("такого поля немає")
            .clone()
    };
    let shown: Vec<_> = a[2].split(',').map(find).collect();
    let filters: Vec<_> = a[3..]
        .iter()
        .map(|c| {
            let (name, value) = c.split_once('=').expect("умова: поле=hex");
            (find(name), value.to_lowercase())
        })
        .collect();
    let hex = |b: &[u8]| b.iter().map(|x| format!("{x:02x}")).collect::<String>();
    db.records(&table, &mut |_, r, _| {
        let value = |f| raw(f, r).map(hex).unwrap_or_else(|| "-".to_string());
        if filters.iter().all(|(f, v)| value(f) == *v) {
            println!("{}", shown.iter().map(value).collect::<Vec<_>>().join(" "));
        }
        Ok(())
    })
    .unwrap();
}
