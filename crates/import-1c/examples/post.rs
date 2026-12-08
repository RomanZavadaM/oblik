//! Проводить у КОПІЇ файла `.1CD` перенесені з Oblik документи: `post копія.1CD база.oblik`.
//! `post файл.1CD база.oblik check 3000` — масова перевірка без запису.
//! `post копія.1CD база.oblik unpost` — скасувати проведення тих самих документів.
//! Для перевірки «скасувати й провести наново» в копії бази Oblik досить додати ідентифікатор
//! наявного документа в таблицю `own_doc`.
use oblik_import_1c::cd::Database;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.len() < 2 || a.len() > 4 {
        eprintln!("використання: post файл.1CD база.oblik");
        std::process::exit(2);
    }
    let base = oblik_storage::open(a[1].as_ref()).unwrap();
    if a.len() == 4 {
        let mut db = Database::open(a[0].as_ref()).unwrap();
        let checked = db.check_posting(&base, a[3].parse().unwrap()).unwrap();
        println!(
            "проводок: {}, збіглися повністю: {}, без зразка: {}",
            checked.entries, checked.exact, checked.skipped
        );
        for (field, count) in checked.differ {
            println!("  не збіглось {field}: {count}");
        }
        return;
    }
    let mut db = Database::open_rw(a[0].as_ref()).unwrap();
    let done = match a.get(2).map(String::as_str) {
        Some("unpost") => db.unpost_documents(&base),
        _ => db.post_documents(&base),
    };
    for (name, result) in done.unwrap() {
        println!("{name}: {result}");
    }
}
