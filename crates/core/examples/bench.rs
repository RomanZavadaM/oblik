//! Заміри часу копії та запису документа: `bench копія.oblik ІДЕНТИФІКАТОР`.
//! Документ копіюється й записується, тому запускати лише на копії бази.
use std::time::Instant;

fn timed<T>(what: &str, run: impl FnOnce() -> oblik_storage::Result<T>) -> T {
    let started = Instant::now();
    let out = run().unwrap_or_else(|e| panic!("{what}: {e}"));
    println!("{what}: {} мс", started.elapsed().as_millis());
    out
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (file, id) = (&a[0], &a[1]);
    let c = timed("open", || oblik_storage::open(file.as_ref()));
    for round in 1..=2 {
        println!("-- прохід {round}");
        let mut input = timed("draft", || oblik_core::draft(&c, id));
        timed("form_data", || oblik_core::form_data(&c, &input.form));
        input.date = "2026-12-07".into();
        timed("preview", || oblik_core::preview(&c, &input, ""));
        let new = timed("save", || oblik_core::save(&c, &input));
        timed("document", || oblik_core::document(&c, &new));
        timed("sections", || oblik_core::sections(&c));
        timed("document_counts", || {
            oblik_core::document_counts(&c, "2026-01-01")
        });
        timed("period_of_data", || oblik_core::period_of_data(&c));
        timed("trial_balance", || {
            oblik_core::trial_balance(&c, "2026-01-01", "2026-12-07")
        });
    }
}
