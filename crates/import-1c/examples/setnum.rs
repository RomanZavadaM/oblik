//! Змінює число в одному записі КОПІЇ файла `.1CD` за складеним ключем:
//! `setnum копія.1CD ТАБЛИЦЯ ПОЛЕ ЧИСЛО ПОЛЕ=hex …` (`-` — NULL; число в найменших
//! одиницях: 25,50 → 2550). Пише лише тоді, коли ключу відповідає рівно один запис.
use oblik_import_1c::cd::Database;
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.len() < 5 {
        eprintln!("використання: setnum файл таблиця поле число поле=hex …");
        std::process::exit(2);
    }
    let keys: Vec<(&str, Option<Vec<u8>>)> = a[4..]
        .iter()
        .map(|c| {
            let (name, value) = c.split_once('=').expect("умова: поле=hex");
            let bytes = (value != "-").then(|| {
                (0..value.len() / 2)
                    .map(|i| u8::from_str_radix(&value[i * 2..i * 2 + 2], 16).expect("hex"))
                    .collect()
            });
            (name, bytes)
        })
        .collect();
    let keys: Vec<_> = keys.iter().map(|(n, v)| (*n, v.as_deref())).collect();
    let mut db = Database::open_rw(a[0].as_ref()).unwrap();
    let table = db
        .tables()
        .unwrap()
        .into_iter()
        .find(|t| t.name == a[1])
        .expect("такої таблиці немає");
    let number = a[3].parse().expect("ціле число");
    match db.patch_number_unique(&table, &keys, (&a[2], number)) {
        Ok(1) => println!("змінено"),
        Ok(n) => {
            println!("не змінено: записів {n}");
            std::process::exit(1);
        }
        Err(e) => {
            println!("ПОМИЛКА: {e}");
            std::process::exit(1);
        }
    }
}
