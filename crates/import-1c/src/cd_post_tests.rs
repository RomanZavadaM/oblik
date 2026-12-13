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
fn the_primary_number_without_incoming_data() {
    assert_eq!(primary_number("5", "tr00-000007"), "5");
    assert_eq!(primary_number("", "tr00-000056"), "56");
}

#[test]
fn a_new_totals_row_starts_from_zero() {
    let table = super::super::describe(
        r#"{"_T",0,{"Fields",{"_FLD1","N",1,15,2,"CS"},{"_TURNOVERDT2","N",1,15,2,"CS"},{"_SPLITTER","N",0,10,0,"CS"}},{"Files",1,0,0}}"#,
    )
    .unwrap();
    let mut row = vec![0; 40];
    put_number(&table, &mut row, "_SPLITTER", 7).unwrap();
    for name in ["_FLD1", "_TURNOVERDT2"] {
        let field = table.field(name).unwrap();
        let at = table.fields[field].offset;
        row[at] = 1;
        put_number(&table, &mut row, name, 12345).unwrap();
    }
    clear_amounts(&table, &mut row).unwrap();
    assert_eq!(numeric(&table, &row, "_FLD1").unwrap(), 0);
    assert_eq!(numeric(&table, &row, "_TURNOVERDT2").unwrap(), 0);
    assert_eq!(numeric(&table, &row, "_SPLITTER").unwrap(), 7);
}

#[test]
fn a_key_takes_the_width_of_the_totals_field() {
    assert_eq!(fitted(&[7, 8], 2), [7, 8]);
    assert_eq!(fitted(&[7, 8], 3), [1, 7, 8]);
    assert_eq!(fitted(&[1, 7, 8], 2), [7, 8]);
}

#[test]
fn a_sequence_keeps_the_end_of_day_of_its_sample() {
    let when = [0x20, 0x26, 0x11, 0x30, 0x12, 0, 0];
    let end = [0x20, 0x26, 0x10, 0x31, 0x23, 0x59, 0x59];
    assert_eq!(sequence_time(&end, when)[4..], [0x23, 0x59, 0x59]);
    assert_eq!(sequence_time(&when, when), when);
}

#[test]
fn calculation_movements_go_with_the_document() {
    for name in ["_CRG390", "_ACCUMRG6708", "_INFORG1"] {
        assert!(holds_movements(name), "{name}");
    }
    for name in [
        "_CRGCHNGR410",
        "_CRGRECALC387",
        "_CRGRECALCCHNGR413",
        "_ACCUMRGT6626",
        "_DOCUMENT134",
        "_SEQ11439",
    ] {
        assert!(!holds_movements(name), "{name}");
    }
}

#[test]
fn retained_service_is_updated_without_duplicating_or_rekeying_it() {
    let table = Table {
        name: "_SEQ1".into(),
        fields: vec![super::super::Field {
            name: "_KEY".into(),
            kind: FieldType::Binary,
            nullable: false,
            length: 1,
            precision: 0,
            offset: 1,
        }],
        record: 3,
        data: 0,
        blob: 0,
        indexed: vec!["_KEY".into()],
        index: 0,
        indexes: vec![],
    };
    let mut inserts = Vec::new();
    let mut updates = Vec::new();
    let old = || Some((5, vec![0, 1, 2]));
    let mut stage = |r| stage_service(&table, old(), r, &mut inserts, &mut updates);
    stage(vec![0, 1, 2]).unwrap();
    stage(vec![0, 1, 3]).unwrap();
    assert!(stage(vec![0, 2, 2]).is_err());
    assert!(inserts.is_empty());
    assert_eq!(updates.len(), 1);
    assert_eq!(updates[0].1, 5);
    assert_eq!(updates[0].2, [0, 1, 3]);
    stage_service(&table, None, vec![0, 1, 2], &mut inserts, &mut updates).unwrap();
    assert_eq!(inserts.len(), 1);
}
