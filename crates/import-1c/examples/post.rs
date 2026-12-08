//! Проводить у КОПІЇ файла `.1CD` перенесені з Oblik документи: `post копія.1CD база.oblik`.
use oblik_import_1c::cd::Database;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.len() != 2 {
        eprintln!("використання: post файл.1CD база.oblik");
        std::process::exit(2);
    }
    let base = oblik_storage::open(a[1].as_ref()).unwrap();
    let mut db = Database::open_rw(a[0].as_ref()).unwrap();
    for (name, result) in db.post_documents(&base).unwrap() {
        println!("{name}: {result}");
    }
}
