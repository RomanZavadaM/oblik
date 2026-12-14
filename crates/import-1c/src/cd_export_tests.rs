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
        Some("ab".to_string())
    );
    assert_eq!(source_of(r#"{ "source" : "cd" }"#).as_deref(), Some("cd"));
    let nested = r#"{"nested":{"source":"ab"}}"#;
    assert_eq!(source_of(nested).as_deref(), Some(""));
    assert_eq!(source_of(r#"{"source":1}"#), None);
    assert_eq!(source_of("{"), None);
    assert!(valid_date("2000-02-29 23:59:59"));
    assert!(valid_date("2024-02-29"));
    assert!(!valid_date("2100-02-29"));
    assert!(!valid_date("2025-02-29"));
    assert!(!valid_date("2026-04-31"));
    assert!(!valid_date("0000-01-01"));
    assert!(!valid_date("2026-01-01 24:00:00"));
    assert!(!valid_date("2026-01-01 00:00:0x"));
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

#[test]
fn an_unknown_value_does_not_fill_an_empty_composite_field() {
    let table = super::super::describe(
        r#"{"_DOCUMENT1",0,{"Fields",{"_FLD1_TYPE","B",0,1,0,"CS"},{"_FLD1_RTREF","B",0,4,0,"CS"},{"_FLD1_RRREF","B",0,16,0,"CS"}},{"Files",1,0,0}}"#,
    )
    .unwrap();
    let base = Connection::open_in_memory().unwrap();
    // порожнє складене значення: вид «невизначено»
    let mut record = vec![0; 22];
    record[1] = 1;
    let before = record.clone();
    let value = Value::Blob(vec![7; 16]);
    put(&base, &table, &mut record, "Fld1", &value).unwrap();
    assert_eq!(record, before);
    // там, де в зразку вже посилання, нове значення записується
    record[1] = REFERENCE;
    put(&base, &table, &mut record, "Fld1", &value).unwrap();
    assert_eq!(&record[6..22], &[7; 16]);
}

#[test]
fn fresh_rows_keep_only_the_document_type() {
    use super::super::Field;

    let mut offset = 1;
    let mut fields = Vec::new();
    for (name, kind, length, nullable) in [
        ("_DOCUMENTTREF", FieldType::Binary, 4, false),
        ("_FLD1RREF", FieldType::Binary, 16, false),
        ("_FLD2_TYPE", FieldType::Binary, 1, false),
        ("_FLD2_RRREF", FieldType::Binary, 16, true),
        ("_FLD3", FieldType::Varying, 8, false),
        ("_FLD4", FieldType::Number, 8, false),
        ("_FLD5", FieldType::Date, 7, false),
    ] {
        let field = Field {
            name: name.into(),
            kind,
            nullable,
            length,
            precision: 0,
            offset,
        };
        offset += field.size();
        fields.push(field);
    }
    let table = Table {
        name: "_DOCUMENTJOURNAL1".into(),
        fields,
        record: offset,
        data: 0,
        blob: 0,
        indexed: vec![],
        index: 0,
        indexes: vec![],
    };
    let sample = vec![0xad; offset];
    let fresh = initial(&table, &sample, false).unwrap();
    assert_eq!(&fresh[1..5], &[0xad; 4]);
    assert!(fresh[5..].iter().all(|b| *b != 0xad));
    assert_eq!(&fresh[5..21], &[0; 16]);
    assert_eq!(&fresh[offset - 7..], &[0, 1, 1, 1, 0, 0, 0]);
    assert_eq!(initial(&table, &sample, true).unwrap(), sample);
    let base = Connection::open_in_memory().unwrap();
    let mut row = Row::new();
    row.insert("X".into(), ("Fld2".into(), Value::Integer(7)));
    assert!(check_parts(&base, &table, &row).is_err());

    // Один і той самий ідентифікатор не гарантує однакову суму.
    let mut order = Row::new();
    order.insert("Сума".into(), ("Fld4".into(), Value::Integer(12005)));
    let mut record = fresh.clone();
    overlay(&base, &table, &mut record, &order).unwrap();
    compare_header(&base, &table, &record, &order).unwrap();
    order.insert("Сума".into(), ("Fld4".into(), Value::Integer(12004)));
    assert!(compare_header(&base, &table, &record, &order).is_err());
    order.insert("Сума".into(), ("Fld4".into(), Value::Integer(12005)));
    compare_header(&base, &table, &record, &order).unwrap();

    let line = |amount| {
        let mut row = Row::new();
        row.insert("Сума".into(), ("Fld4".into(), Value::Integer(amount)));
        row
    };
    let mut rows = [line(100), line(200)];
    let mut records = [fresh.clone(), fresh];
    for (row, bytes) in rows.iter().zip(records.iter_mut()) {
        overlay(&base, &table, bytes, row).unwrap();
    }
    compare_lines(&base, &table, &mut rows, &mut records).unwrap();
    let mut changed = [line(101), line(199)];
    assert!(compare_lines(&base, &table, &mut changed, &mut records).is_err());
    assert!(compare_lines(&base, &table, &mut rows, &mut records[..1]).is_err());
    assert!(compare_lines(&base, &table, &mut rows[..1], &mut records).is_err());
    compare_lines(&base, &table, &mut rows, &mut records).unwrap();
}
