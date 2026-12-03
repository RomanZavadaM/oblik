//! Показує будову файлу без значень даних: `cargo run --release --example outline -- файл.dt`.
use oblik_import_1c::tokens::Tokens;
use std::collections::BTreeMap;

fn main() -> std::io::Result<()> {
    let path = std::env::args().nth(1).expect("вкажіть файл .dt");
    let (mut depth, mut count) = (0usize, 0u64);
    let mut lists = BTreeMap::<usize, u64>::new();
    let mut top: Vec<(u64, u64)> = Vec::new(); // (номер першого токена, дочірніх списків)
    for token in Tokens::new(oblik_import_1c::open(path.as_ref())?) {
        let token = token?;
        if token.close {
            depth = depth.saturating_sub(1);
        }
        if token.open {
            depth += 1;
            *lists.entry(depth).or_default() += 1;
            if depth == 2 {
                top.push((count, 0));
            } else if depth == 3 {
                if let Some(last) = top.last_mut() {
                    last.1 += 1;
                }
            }
        }
        count += 1;
    }
    println!("токенів {count}, кінцева глибина {depth}");
    println!("списків за глибиною: {lists:?}");
    println!("списків 2-го рівня: {}", top.len());
    for (i, (at, children)) in top.iter().enumerate().take(40) {
        println!("  #{i}: токен {at}, дочірніх {children}");
    }
    Ok(())
}
