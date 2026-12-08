use super::*;

/// Вигадані посилання; різниця значень входить у число з вагою за місцем виду.
#[test]
fn the_side_hash_follows_changed_values() {
    let mut first = [0u8; 16];
    first[0] = 1;
    first[12] = 2;
    assert_eq!(part(&[8], &[0, 0, 0, 3], &first), 2 * 625 + 125 + 75);
    // середні слова посилання на число не впливають
    first[5] = 200;
    assert_eq!(part(&[8], &[0, 0, 0, 3], &first), 2 * 625 + 125 + 75);
    assert_eq!(rehash(100, &[(10, 11), (7, 7), (1, 3)]), 100 + 25 + 2);
    // «не визначено» відрізняється на сталу
    assert_eq!(
        part(&[1], &[0; 4], &[0; 16]),
        part(&[8], &[0; 4], &[0; 16]).wrapping_add(0x7fff_ffe7)
    );
    // число знакове, 32-бітне
    assert_eq!(rehash(i64::from(i32::MAX), &[(0, 1)]), i64::from(i32::MIN));
    assert_eq!(rehash(-5, &[]), -5);
}

#[test]
fn equal_totals_are_summed() {
    let total = |delta| Total {
        table: "T".into(),
        keys: vec![("K".into(), vec![1])],
        deltas: vec![("R".into(), delta)],
    };
    let mut totals = Vec::new();
    add(&mut totals, total(5));
    add(&mut totals, total(-2));
    assert_eq!(totals.len(), 1);
    assert_eq!(totals[0].deltas, [("R".to_string(), 3)]);
    assert!(same(Some(&[1, 2, 3]), &[2, 3]));
    assert!(!same(Some(&[3]), &[2, 3]));
}

#[test]
fn the_primary_number_follows_the_sample() {
    assert_eq!(primary_number("", "5", "tr00-000007"), "");
    assert_eq!(primary_number("4", "5", "tr00-000007"), "5");
    assert_eq!(primary_number("4", "", "tr00-000056"), "56");
}
