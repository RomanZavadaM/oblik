//! Проводить у КОПІЇ файла `.1CD` перенесені з Oblik документи: `post копія.1CD база.oblik`.
//! `post файл.1CD база.oblik check 3000` — масова перевірка без запису.
//! `post копія.1CD база.oblik unpost` — скасувати проведення тих самих документів.
//! Для перевірки «скасувати й провести наново» в копії бази Oblik досить додати ідентифікатор
//! наявного документа в таблицю `own_doc`.
use oblik_import_1c::cd::Database;

fn valid(a: &[String]) -> bool {
    match a {
        [_, _] => true,
        [_, _, mode] => mode == "unpost",
        [_, _, mode, n] => mode == "check" && n.parse::<usize>().is_ok_and(|v| v > 0),
        _ => false,
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if !valid(&a) {
        eprintln!("використання: post копія.1CD база.oblik [unpost | check кількість]");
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

#[test]
fn incomplete_check_never_posts() {
    let args = |s: &str| s.split_whitespace().map(String::from).collect::<Vec<_>>();
    for s in ["a b check", "a b typo", "a b check 0", "a b typo 3"] {
        assert!(!valid(&args(s)));
    }
    for s in ["a b", "a b unpost", "a b check 500"] {
        assert!(valid(&args(s)));
    }
}
