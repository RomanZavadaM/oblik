//! Копіює документ у КОПІЇ файла `.1CD`:
//! `clone копія.1CD _DOCUMENT170 посилання-зразка(hex) номер РРРРММДДггххсс [скільки]`.
//! Коли `скільки` більше одного, остання група цифр номера зростає.
use oblik_import_1c::cd::{Database, NewDocument};

fn bytes<const N: usize>(text: &str) -> [u8; N] {
    assert_eq!(text.len(), N * 2, "неправильна довжина: {text}");
    std::array::from_fn(|i| u8::from_str_radix(&text[i * 2..i * 2 + 2], 16).expect("hex"))
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.len() < 5 {
        eprintln!("використання: clone файл таблиця посилання номер дата [скільки]");
        std::process::exit(2);
    }
    let source: [u8; 16] = bytes(&a[2]);
    let date: [u8; 7] = bytes(&a[4]);
    let count: u32 = a.get(5).map_or(1, |n| n.parse().expect("кількість"));
    let digits = a[3].chars().rev().take_while(char::is_ascii_digit).count();
    let (head, tail) = a[3].split_at(a[3].len() - digits);
    let first: u32 = tail.parse().expect("номер має закінчуватися цифрами");
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos() as u32;
    let mut db = Database::open_rw(a[0].as_ref()).unwrap();
    for i in 0..count {
        let mut id = source;
        for (b, x) in id[..4]
            .iter_mut()
            .zip((seed | 1).wrapping_add(2 * i).to_be_bytes())
        {
            *b ^= x;
        }
        let new = NewDocument {
            id,
            number: format!("{head}{:0digits$}", first + i),
            date,
        };
        match db.clone_document(&a[1], &source, &new) {
            Ok(rows) => println!("{}: {rows:?}", new.number),
            Err(e) => {
                println!("ПОМИЛКА: {e}. Цю копію бази далі не використовувати.");
                std::process::exit(1);
            }
        }
    }
}
