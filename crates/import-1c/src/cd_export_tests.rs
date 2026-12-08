use super::*;

#[test]
fn encodes_references_and_dates_as_the_file_stores_them() {
    let id: Vec<u8> = (1..=16).collect();
    let file = stored(&id).unwrap();
    // перестановка імпорту повертає той самий ідентифікатор
    let back: Vec<u8> = (0..8)
        .map(|i| file[15 - i])
        .chain((0..8).map(|i| file[i]))
        .collect();
    assert_eq!(back, id);
    assert_eq!(
        date("2026-12-08 13:05:09"),
        Some([0x20, 0x26, 0x12, 0x08, 0x13, 0x05, 0x09])
    );
    assert_eq!(date("2026-12-08"), Some([0x20, 0x26, 0x12, 0x08, 0, 0, 0]));
    assert_eq!(date("колись"), None);
    assert_eq!(
        source_of(r#"{"form":"x","source":"ab","order":""}"#),
        "ab".to_string()
    );
}

#[test]
fn journal_takes_values_by_requisite_names() {
    let column = |field: &str, name: &str| Column {
        field: field.into(),
        name: name.into(),
    };
    let journal = Source {
        id: 1,
        columns: vec![
            column("Fld1", "Доход"),
            column("Fld2", "Валюта"),
            column("Posted", "Posted"),
        ],
        target: "_DOCUMENTJOURNAL1".into(),
    };
    let header: Row = [
        ("СуммаДокумента", Value::Integer(5)),
        ("ВалютаДокумента", Value::Blob(vec![1; 16])),
    ]
    .into_iter()
    .map(|(n, v)| (n.to_string(), ("X".to_string(), v)))
    .collect();
    let row = journal_row(&journal, &header);
    assert_eq!(row["Доход"], ("Fld1".to_string(), Value::Integer(5)));
    assert_eq!(row["Валюта"].0, "Fld2");
    assert!(!row.contains_key("Posted"));
}
