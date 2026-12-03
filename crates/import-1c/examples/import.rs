//! Імпорт з командного рядка: `cargo run --release --example import -- файл.dt нова.oblik`.
//! Друкує лише підрахунки, без даних.
fn main() {
    let mut args = std::env::args().skip(1);
    let (Some(source), Some(target)) = (args.next(), args.next()) else {
        panic!("вкажіть файл .dt і шлях нової бази");
    };
    let started = std::time::Instant::now();
    match oblik_import_1c::import(source.as_ref(), target.as_ref(), &mut |p| {
        eprintln!("{} {}/{} рядків {}", p.stage, p.done, p.total, p.rows);
    }) {
        Ok(summary) => println!("{summary:?} за {:?}", started.elapsed()),
        Err(e) => println!("ПОМИЛКА: {e}"),
    }
}
