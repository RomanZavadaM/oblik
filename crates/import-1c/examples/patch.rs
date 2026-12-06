//! Змінює одне поле одного запису в КОПІЇ файла `.1CD`:
//! `patch копія.1CD ТАБЛИЦЯ КЛЮЧОВЕ_ПОЛЕ ЗНАЧЕННЯ_КЛЮЧА_hex ПОЛЕ НОВИЙ_ТЕКСТ`
//! (або `число:12345` для числового поля, у найменших одиницях: 25,50 → 2550).
//! Ключ — байти поля, як лежать у файлі (hex). Поле з індексу змінити не дозволяє.
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.len() != 6 {
        eprintln!("використання: patch файл таблиця ключове_поле ключ_hex поле текст");
        std::process::exit(2);
    }
    let key: Vec<u8> = (0..a[3].len() / 2)
        .map(|i| u8::from_str_radix(&a[3][i * 2..i * 2 + 2], 16).expect("ключ у hex"))
        .collect();
    let mut db = oblik_import_1c::cd::Database::open_rw(a[0].as_ref()).unwrap();
    let table = db
        .tables()
        .unwrap()
        .into_iter()
        .find(|t| t.name == a[1])
        .expect("такої таблиці немає");
    let done = match a[5].strip_prefix("число:") {
        Some(n) => db.patch_number(
            &table,
            (&a[2], &key),
            (&a[4], n.parse().expect("ціле число")),
        ),
        None => db.patch(&table, (&a[2], &key), (&a[4], &a[5])),
    };
    match done {
        Ok(true) => println!("змінено"),
        Ok(false) => println!("запис не знайдено"),
        Err(e) => println!("ПОМИЛКА: {e}"),
    }
}
