//! Показує перші записи таблиці копії `.1CD`: ключ і сире значення поля (hex):
//! `show файл.1CD ТАБЛИЦЯ КЛЮЧОВЕ_ПОЛЕ ПОЛЕ [скільки]`.
use oblik_import_1c::cd::{raw, Database};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.len() < 4 {
        eprintln!("використання: show файл таблиця ключове_поле поле [скільки]");
        std::process::exit(2);
    }
    let limit: usize = a.get(4).map_or(10, |n| n.parse().unwrap());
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
    let (key, value) = (find(&a[2]), find(&a[3]));
    let hex = |b: &[u8]| b.iter().map(|x| format!("{x:02x}")).collect::<String>();
    let mut shown = 0;
    db.records(&table, &mut |_, r, _| {
        if shown < limit {
            shown += 1;
            println!(
                "{} {}",
                raw(&key, r).map(hex).unwrap_or_default(),
                raw(&value, r).map(hex).unwrap_or_default()
            );
        }
        Ok(())
    })
    .unwrap();
}
