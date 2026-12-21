use super::*;

/// База з двома субрахунками, одним окремим рахунком і трьома проводками (вигадані дані).
fn base() -> (tempfile::TempDir, Connection) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.oblik");
    oblik_storage::create(&path).unwrap();
    let c = oblik_storage::open(&path).unwrap();
    c.execute_batch(
        "INSERT INTO account VALUES (x'01','30','Готівка',NULL,'30',0), (x'02','301','Каса',x'01','301',0),
             (x'03','70','Доходи',NULL,'70',0), (x'09','МЦ','Поза балансом',NULL,'z',1);
         INSERT INTO entry (period,doc,line,dt,ct,amount,active) VALUES
             ('2025-12-31 10:00:00',x'aa',1,x'02',x'03',10000,1),
             ('2026-01-15 10:00:00',x'bb',1,x'02',x'03',2550,1),
             ('2026-01-31 23:59:59',x'bb',2,x'03',x'02',50,1),
             ('2026-01-20 10:00:00',x'cc',1,x'02',x'03',999,0),
             ('2026-01-20 10:00:00',x'dd',1,x'09',NULL,700,1),
             ('2026-02-01 00:00:00',x'ee',1,x'02',x'03',1,1);
         INSERT INTO ref VALUES (x'bb','Документ №1'), (x'f1','Покупець');
         INSERT INTO entry_dim VALUES (x'bb',1,1,NULL,x'f1');",
    )
    .unwrap();
    (dir, c)
}

#[test]
fn balance_with_opening_turnovers_and_parents() {
    let (_dir, c) = base();
    let b = trial_balance(&c, "2026-01-01", "2026-01-31").unwrap();
    let row = |code: &str| b.rows.iter().find(|r| r.code == code).unwrap();
    let expected = Sums {
        opening: 10000,
        debit: 2550,
        credit: 50,
    };
    assert_eq!(row("301").sums, expected);
    assert_eq!(row("30").sums, expected);
    assert_eq!((row("30").level, row("301").level), (0, 1));
    // дебет дорівнює кредиту; позабалансовий рахунок у підсумок не входить
    assert_eq!(b.total_kopecks, [10000, 10000, 2600, 2600, 12500, 12500]);
    assert!(row("МЦ").off_balance);
    // батьківський рахунок видно, навіть якщо суми його субрахунків взаємно гасяться
    c.execute_batch(
        "INSERT INTO account VALUES (x'05','1','Клас',NULL,'1',0),
             (x'06','10','Актив',x'05','10',0), (x'07','13','Знос',x'05','13',0);
         INSERT INTO entry (period,line,dt,ct,amount,active) VALUES
             ('2025-01-01 00:00:00',1,x'06',x'07',500,1);",
    )
    .unwrap();
    let b2 = trial_balance(&c, "2026-01-01", "2026-01-31").unwrap();
    assert!(b2.rows.iter().any(|r| r.code == "1"));
    assert!(trial_balance(&c, "", "2026-01-31").is_err());
}

#[test]
fn card_of_parent_account_with_analytics() {
    let (_dir, c) = base();
    let card = account_card(&c, "01", "2026-01-01", "2026-01-31", None, 0).unwrap();
    assert_eq!(card.total, 2);
    assert_eq!(card.rows[0].document, "Документ №1");
    assert_eq!(card.rows[0].debit_account, "‹02›");
    assert_eq!(card.rows[0].credit_analytics, "Покупець");
    assert_eq!(card.rows[0].amount, "25,50");
}

#[test]
fn any_table_can_be_read_and_searched() {
    let (_dir, c) = base();
    c.execute_batch(
        "CREATE TABLE t7 (c0, c1);
         INSERT INTO src_table VALUES (7,'Reference1','Товари','Товари','Довідник',2);
         INSERT INTO src_column VALUES (7,0,'Description','Description','Назва','str',0),
             (7,1,'Fld1','Ціна','Ціна','num',2);
         INSERT INTO t7 VALUES ('Цукор', 123456), ('Сіль', NULL);",
    )
    .unwrap();
    assert_eq!(tables(&c).unwrap()[0].title, "Товари");
    let page = table_rows(&c, 7, &search("ЦУК"), 0).unwrap();
    assert_eq!(page.total, 1);
    assert_eq!(page.rows[0], ["Цукор", "1\u{a0}234,56"]);
    assert_eq!(table_rows(&c, 7, &search(""), 0).unwrap().total, 2);
    assert!(table_rows(&c, 8, &search(""), 0).is_err());

    // відбір по колонці та сортування по будь-якій колонці
    let by = |columns: &[(i64, &str)], sort| Filter {
        columns: columns.iter().map(|(p, t)| (*p, t.to_string())).collect(),
        sort,
        ..Filter::default()
    };
    let all = table_rows(&c, 7, &by(&[], None), 0).unwrap();
    let (name, price) = (all.positions[0], all.positions[1]);
    let names = |filter: &Filter| -> Vec<String> {
        let page = table_rows(&c, 7, filter, 0).unwrap();
        page.rows.into_iter().map(|mut r| r.remove(0)).collect()
    };
    assert_eq!(names(&by(&[(name, "цу")], None)), ["Цукор"]);
    assert_eq!(names(&by(&[(price, ">1000")], None)), ["Цукор"]);
    assert_eq!(names(&by(&[(price, "1234,56")], None)), ["Цукор"]);
    assert!(names(&by(&[(price, "0..1"), (name, "цу")], None)).is_empty());
    assert!(table_rows(&c, 7, &by(&[(price, "абв")], None), 0).is_err());
    let up = names(&by(&[], Some((name, false))));
    let mut down = names(&by(&[], Some((name, true))));
    down.reverse();
    assert_eq!(up, down);
}

#[test]
fn money_format() {
    assert_eq!(date_ua("2026-01-31"), "31.01.2026");
    assert_eq!(date_ua("2026-01-31 00:00:00"), "31.01.2026");
    assert_eq!(date_ua("2026-01-31 12:30:00"), "31.01.2026 12:30:00");
    assert_eq!(money(0), "");
    assert_eq!(money(-5), "-0,05");
    assert_eq!(money(123_456_789), "1\u{a0}234\u{a0}567,89");
}

fn search(text: &str) -> Filter {
    Filter {
        search: text.into(),
        ..Filter::default()
    }
}

#[test]
fn analytics_expands_the_balance_and_filters_the_card() {
    let (_dir, c) = base();
    c.execute_batch(
        "INSERT INTO ref VALUES (x'e1','Контрагент'), (x'f2','Постачальник');
         INSERT INTO entry (period,doc,line,dt,ct,amount,active) VALUES
             ('2026-01-05 00:00:00',x'a1',1,x'03',x'02',700,1);
         UPDATE entry_dim SET kind = x'e1';
         INSERT INTO entry_dim VALUES (x'a1',1,1,x'e1',x'f2'), (x'aa',1,0,x'e1',x'f1');",
    )
    .unwrap();
    let kinds = analytics_kinds(&c, "02").unwrap();
    assert_eq!((kinds.len(), kinds[0].title.as_str()), (1, "Контрагент"));
    let a = analytics(&c, "02", "e1", "2026-01-01", "2026-01-31").unwrap();
    // обороти груп разом дорівнюють оборотам рахунку, сальдо розгорнуте
    let b = trial_balance(&c, "2026-01-01", "2026-01-31").unwrap();
    let account = b.rows.iter().find(|r| r.code == "301").unwrap().sums;
    assert_eq!(
        (a.total_kopecks[2], a.total_kopecks[3]),
        (account.debit, account.credit)
    );
    assert_eq!(
        a.total_kopecks[4] as i64 - a.total_kopecks[5],
        account.opening + account.debit - account.credit
    );
    assert!(a.total_kopecks[4] > 0 && a.total_kopecks[5] > 0);
    let supplier = a.rows.iter().find(|r| r.title == "Постачальник").unwrap();
    let only = Only {
        kind: "e1".into(),
        value: supplier.key.clone(),
    };
    let card = account_card(&c, "02", "2026-01-01", "2026-01-31", Some(&only), 0).unwrap();
    assert_eq!((card.total, card.rows[0].amount.as_str()), (1, "7,00"));
}

/// Документ із табличною частиною та регістр із його рухами.
fn with_document(c: &Connection) {
    c.execute_batch(
        "CREATE TABLE t1 (c0,c1,c2); CREATE TABLE t2 (c0,c1,c2); CREATE TABLE t3 (c0,c1,c2);
         INSERT INTO src_table VALUES (1,'Document5','Рахунок','Рахунок','Документ',1),
             (2,'Document5.VT6','Рахунок.Товари','Рахунок: Товари','Таблична частина',2),
             (3,'AccumRg7','Продажі','Продажі','Регістр накопичення',3);
         INSERT INTO src_column VALUES (1,0,'ID','ID','Посилання','ref',0),
             (1,1,'Date_Time','Date_Time','Дата','date',0), (1,2,'Number','Number','Номер','str',0),
             (2,0,'_Owner','_Owner','Власник','ref',0), (2,1,'LineNo8','LineNo','Рядок','num',0),
             (2,2,'Fld9','Сума','Сума','num',2),
             (3,0,'Period','Period','Період','date',0), (3,1,'Recorder','Recorder','Реєстратор','ref',0),
             (3,2,'Fld10','Сума','Сума','num',2);
         INSERT INTO t1 VALUES (x'bb','2026-01-15 00:00:00','1');
         INSERT INTO t2 VALUES (x'bb',2,300), (x'bb',1,200);
         INSERT INTO t3 VALUES ('2026-01-15 00:00:00',x'bb',500), ('2026-02-01 00:00:00',x'cc',70),
             ('2026-02-02 00:00:00',x'cc',30);",
    )
    .unwrap();
}

#[test]
fn documents_are_counted_from_the_working_period() {
    let (_dir, c) = base();
    with_document(&c);
    let of = |from: &str| {
        document_counts(&c, from)
            .unwrap()
            .into_iter()
            .find(|(id, _)| *id == 1)
            .map(|(_, n)| n)
    };
    assert_eq!(of("2026-01-01"), Some(1));
    assert_eq!(of("2026-02-01"), Some(0));
    assert!(document_counts(&c, "колись").is_err());
}

#[test]
fn document_card_collects_everything() {
    let (_dir, c) = base();
    with_document(&c);
    let d = document(&c, "bb").unwrap();
    assert_eq!(d.title, "Документ №1");
    assert_eq!(
        (d.fields[0].name.as_str(), d.fields[0].value.as_str()),
        ("Дата", "15.01.2026")
    );
    assert_eq!(d.parts[0].title, "Товари");
    assert_eq!(d.parts[0].rows, [["1", "2,00"], ["2", "3,00"]]);
    assert_eq!(d.movements[0].rows, [["15.01.2026", "5,00"]]);
    assert_eq!(d.entries.len(), 2);
    assert!(document(&c, "f1").is_err());
}

#[test]
fn every_reference_leads_to_a_card_that_knows_where_it_is_used() {
    let (_dir, c) = base();
    with_document(&c);
    // довідник покупців; документ і проводка посилаються на покупця
    c.execute_batch(
        "CREATE TABLE t4 (c0,c1);
         INSERT INTO src_table VALUES (4,'Reference2','Контрагенты','Покупці','Довідник',1);
         INSERT INTO src_column VALUES (4,0,'ID','ID','Посилання','ref',0),
             (4,1,'Description','Description','Назва','str',0),
             (1,3,'Fld20','Контрагент','Контрагент','ref',0);
         ALTER TABLE t1 ADD COLUMN c3;
         INSERT INTO t4 VALUES (x'f1','Покупець');
         UPDATE t1 SET c3 = x'f1';",
    )
    .unwrap();
    let doc = document(&c, "bb").unwrap();
    let partner = doc.fields.iter().find(|f| f.name == "Контрагент").unwrap();
    assert_eq!(partner.link.as_deref(), Some("f1"));
    let entry = &doc.entries[0];
    assert_eq!(entry.debit_account_link.as_deref(), Some("02"));
    assert_eq!(entry.debit_links.len(), 0);
    assert_eq!(entry.credit_links[0].id.as_deref(), Some("f1"));

    let card = document(&c, "f1").unwrap();
    assert_eq!(
        (card.kind.as_str(), card.table.as_str()),
        ("Довідник", "Покупці")
    );
    let used = usages(&c, "f1").unwrap();
    assert_eq!(used.places.len(), 1);
    assert_eq!(
        (used.places[0].column.as_str(), used.places[0].count),
        ("Контрагент", 1)
    );
    assert_eq!(used.entries, 1);
    let rows = usage_rows(&c, "f1", used.places[0].table, used.places[0].pos, 0).unwrap();
    assert_eq!((rows.total, rows.documents[0].as_deref()), (1, Some("bb")));
    assert_eq!(usage_entries(&c, "f1", 0).unwrap().total, 1);

    // з групи та з рядка аналітики теж можна перейти в картку
    let by = table_groups(&c, 1, 3, &Filter::default()).unwrap();
    assert_eq!(by.links, [Some("f1".to_string())]);
    // рахунок — теж об'єкт
    let account = document(&c, "02").unwrap();
    assert!(account.account);
    assert_eq!(account.fields[2].link.as_deref(), Some("01"));
    assert!(usages(&c, "02").unwrap().entries > 0);
}

#[test]
fn any_register_can_be_grouped() {
    let (_dir, c) = base();
    with_document(&c);
    c.execute_batch("INSERT INTO t1 VALUES (x'cc','2026-02-01 00:00:00','2');")
        .unwrap();
    let all = Filter::default();
    let months = table_groups(&c, 3, 0, &all).unwrap();
    assert_eq!(
        months.rows,
        [["01.2026", "1", "5,00"], ["02.2026", "2", "1,00"]]
    );
    let by_document = table_groups(&c, 3, 1, &all).unwrap();
    assert_eq!(by_document.total, 2);
    // перехід від групи до її рядків
    let only = Filter {
        group: Some((0, months.keys[1].clone())),
        to: "2026-02-01".into(),
        ..Filter::default()
    };
    let page = table_rows(&c, 3, &only, 0).unwrap();
    assert_eq!((page.total, page.documents[0].as_deref()), (1, Some("cc")));
    assert!(table_groups(&c, 3, 9, &all).is_err());
}

#[test]
fn sections_group_tables_by_function() {
    let (_dir, c) = base();
    with_document(&c);
    c.execute_batch(
        "UPDATE src_table SET name = 'ОперацияБух' WHERE id = 1;
         INSERT INTO src_table VALUES (4,'Document9','Невідомий','Невідомий','Документ',1),
             (5,'Reference1','Контрагенты','Контрагенти','Довідник',1),
             (6,'Reference2','УдалитьСтаре','Старе','Довідник',1);",
    )
    .unwrap();
    let all = sections(&c).unwrap();
    let titles: Vec<&str> = all.iter().map(|s| s.title.as_str()).collect();
    assert_eq!(
        titles,
        [
            "Купівлі",
            "Продажі",
            "Операції",
            "Інші документи",
            "Довідники"
        ]
    );
    assert_eq!(all[2].groups[0].tables[0].id, 1);
    assert_eq!(all[3].groups[0].tables[0].id, 4);
    assert_eq!(all[4].groups[0].tables.len(), 1);
    // довідник, який веде бухгалтер, — у «Щоденних»
    assert_eq!(all[4].groups[0].title, "Щоденні");
}

#[test]
fn analytics_kinds_come_from_the_chart_that_has_the_account() {
    let (_dir, c) = base();
    with_forms(&c);
    // порожня таблиця іншого плану рахунків (податкового) стоїть першою
    c.execute_batch(
        "CREATE TABLE t0 (c0,c1,c2);
         INSERT INTO src_table VALUES
             (0,'Acc1.ExtDim1','Налоговый.Налоговый','Податковий','Таблична частина',0);
         INSERT INTO src_column VALUES (0,0,'_Owner','_Owner','Власник','ref',0),
             (0,1,'LineNo','LineNo','Рядок','num',0), (0,2,'DimKind','DimKind','Вид','ref',0);",
    )
    .unwrap();
    assert_eq!(input::kinds_of(&c, &[0x36]).unwrap().len(), 2);
}

#[test]
fn a_kind_without_values_is_searched_only_once() {
    let (_dir, c) = base();
    with_forms(&c);
    let kind = [0x77u8];
    assert_eq!(input::values_of(&c, &kind).unwrap(), input::Values::Unknown);
    let saved: i64 = c
        .query_row(
            "SELECT count(*) FROM settings WHERE key = 'субконто.77' AND value = '-'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(saved, 1);
    assert_eq!(input::values_of(&c, &kind).unwrap(), input::Values::Unknown);
    // з'явилося значення — позначка знімається, і джерело визначається наново
    c.execute_batch("INSERT INTO entry_dim VALUES (x'e5', 1, 0, x'77', x'c1');")
        .unwrap();
    assert_eq!(
        input::values_of(&c, &kind).unwrap(),
        input::Values::Catalog("ДоговорыКонтрагентов".into())
    );
}

/// Документ надходження грошей, рахунки з субконто та два борги за договором.
fn with_forms(c: &Connection) {
    c.execute_batch(
        "CREATE TABLE t1 (c0,c1,c2,c3,c4,c5,c6); CREATE TABLE t2 (c0,c1,c2);
         CREATE TABLE t3 (c0,c1); CREATE TABLE t4 (c0,c1,c2,c3,c4,c5,c6);
         INSERT INTO src_table VALUES
             (1,'Document1','ПриходныйКассовыйОрдер','Касовий ордер','Документ',0),
             (2,'Acc2.VT3','Хозрасчетный.ВидыСубконто','Рахунки: Види субконто','Таблична частина',3),
             (3,'Reference4','ДоговорыКонтрагентов','Договори','Довідник',1),
             (4,'AccumRg5','КнигаДоходовРасходовПоЕдиномуНалогу','Книга доходів','Регістр накопичення',0);
         INSERT INTO src_column VALUES
             (1,0,'ID','ID','Посилання','ref',0), (1,1,'Date_Time','Date_Time','Дата','date',0),
             (1,2,'Number','Number','Номер','str',0), (1,3,'Fld1','СуммаДокумента','Сума','num',2),
             (1,4,'Fld2','СчетКасса','Каса','ref',0), (1,5,'Fld3','ДоговорКонтрагента','Договір','ref',0),
             (1,6,'Posted','Posted','Проведено','bool',0),
             (2,0,'_Owner','_Owner','Власник','ref',0), (2,1,'LineNo','LineNo','Рядок','num',0),
             (2,2,'DimKind','DimKind','Вид','ref',0),
             (3,0,'ID','ID','Посилання','ref',0), (3,1,'Description','Description','Назва','str',0),
             (4,0,'Period','Period','Період','date',0), (4,1,'Recorder','Recorder','Реєстратор','ref',0),
             (4,2,'LineNo','LineNo','Рядок','num',0), (4,3,'Active','Active','Активність','bool',0),
             (4,4,'Fld4','Организация','Організація','ref',0), (4,5,'Fld5','Статья','Стаття','ref',0),
             (4,6,'Fld6','Сумма','Сума','num',2);
         INSERT INTO t2 VALUES (x'36',1,x'c0'), (x'36',2,x'd0');
         INSERT INTO t3 VALUES (x'c1','Договір');
         INSERT INTO account VALUES (x'30',  '30', 'Каса', NULL, '30', 0),
             (x'36', '36', 'Покупці', NULL, '36', 0), (x'70', '70', 'Дохід', NULL, '70', 0);
         INSERT INTO ref VALUES (x'30','30'), (x'36','36'), (x'70','70'), (x'c1','Договір'),
             (x'c0','Договори'), (x'd0','Документи розрахунків'),
             (x'e5','Продаж 1'), (x'e6','Продаж 2'), (x'5a','Виручка');
         INSERT INTO t1 VALUES (x'e5','2025-01-01 12:00:00','КО-007',0,NULL,NULL,1),
             (x'e6','2025-01-02 12:00:00','КО-009',0,NULL,NULL,1);
         INSERT INTO entry (period,doc,line,dt,ct,amount,active) VALUES
             ('2025-01-01 12:00:00',x'e5',1,x'36',x'70',1000,1),
             ('2025-01-02 12:00:00',x'e6',1,x'36',x'70',500,1);
         INSERT INTO entry_dim VALUES
             (x'e5',1,0,x'c0',x'c1'), (x'e5',1,0,x'd0',x'e5'),
             (x'e6',1,0,x'c0',x'c1'), (x'e6',1,0,x'd0',x'e6');",
    )
    .unwrap();
}

fn receipt(amount: &str) -> Input {
    let side = |account: &str, dims: &[(&str, &str)]| Side {
        account: account.into(),
        dims: dims
            .iter()
            .map(|(kind, value)| Dim {
                kind: (*kind).into(),
                value: (*value).into(),
                title: String::new(),
            })
            .collect(),
        quantity: String::new(),
    };
    Input {
        form: "ПриходныйКассовыйОрдер".into(),
        date: "2025-02-01".into(),
        lines: vec![Line {
            dt: side("30", &[]),
            ct: side("36", &[("c0", "bc1")]),
            amount: amount.into(),
            income: "b5a".into(),
            ..Line::default()
        }],
        ..Input::default()
    }
}

fn count(c: &Connection, sql: &str) -> i64 {
    c.query_row(sql, [], |r| r.get(0)).unwrap()
}

#[test]
fn a_copy_keeps_header_requisites_and_gets_the_next_order_number() {
    let (_dir, c) = base();
    with_forms(&c);
    c.execute_batch(
        "ALTER TABLE t1 ADD COLUMN c7; ALTER TABLE t1 ADD COLUMN c8;
         INSERT INTO src_column VALUES (1,7,'Fld7','Основание','Підстава','str',0),
             (1,8,'Fld8','НомерОрдера','Номер ордеру','str',0);",
    )
    .unwrap();
    let first = save(&c, &receipt("12")).unwrap();
    c.execute_batch("UPDATE t1 SET c7 = 'Договір' WHERE c8 = '1';")
        .unwrap();
    let copy = Input {
        source: first,
        ..receipt("5")
    };
    let second = save(&c, &copy).unwrap();
    let copied = "SELECT count(*) FROM t1 WHERE c7 = 'Договір' AND c8 = '2'";
    assert_eq!(count(&c, copied), 1);
    // зміна документа не міняє його номера ордера
    let mut edit = own(&c, &second).unwrap().unwrap();
    edit.lines[0].amount = "6".into();
    save(&c, &edit).unwrap();
    assert_eq!(count(&c, copied), 1);
}

#[test]
fn payment_closes_oldest_debts_and_can_be_edited_and_deleted() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("f.oblik");
    oblik_storage::create(&path).unwrap();
    let c = oblik_storage::open(&path).unwrap();
    with_forms(&c);
    assert_eq!(forms(&c).unwrap().len(), 1);
    let data = form_data(&c, "ПриходныйКассовыйОрдер").unwrap();
    let debtor = data.accounts.iter().find(|a| a.code == "36").unwrap();
    assert_eq!(debtor.dims[0].catalog, "ДоговорыКонтрагентов");
    assert!(debtor.dims[1].auto);
    assert_eq!(values(&c, "c0", "дог", "").unwrap()[0].value, "bc1");

    // перегляд проводок нічого не записує
    let rows = preview(&c, &receipt("17,00"), "").unwrap();
    let amounts: Vec<&str> = rows.iter().map(|r| r.amount.as_str()).collect();
    assert_eq!(amounts, ["10,00", "5,00", "2,00"]);
    assert!(rows[0].credit_analytics.ends_with("Продаж 1"));
    assert!(rows[2].credit_analytics.contains("Касовий ордер №КО-010"));
    assert_eq!(count(&c, "SELECT count(*) FROM entry"), 2);

    let id = save(&c, &receipt("12")).unwrap();
    let doc = document(&c, &id).unwrap();
    assert_eq!(doc.title, "Касовий ордер №КО-010 від 01.02.2025");
    assert_eq!(doc.entries.len(), 2);
    assert_eq!(doc.movements[0].title, "Книга доходів");
    assert_eq!(count(&c, "SELECT sum(c6) FROM t4"), 1200);

    // друк: вбудований бланк і бланк користувача, чинний з дати
    assert_eq!(doc.prints[0].id, "ko1");
    let printed = print(&c, &id, "ko1", None).unwrap();
    assert!(!printed.own);
    for part in [
        "КО-010",
        "01 лютого 2025",
        "Дванадцять гривень 00 копійок",
        ">36<",
    ] {
        assert!(printed.html.contains(part), "{part}");
    }
    assert!(print(&c, &id, "ko2", None).is_err());
    // будь-який реквізит доступний бланку під своєю внутрішньою назвою
    std::fs::write(dir.path().join("ko1@2024-01-01.html"), "{{doc.Number}}").unwrap();
    assert_eq!(
        print(&c, &id, "ko1", Some(dir.path())).unwrap().html,
        "КО-010"
    );
    std::fs::write(dir.path().join("ko1@2025-01-01.html"), "свій {{number}}").unwrap();
    std::fs::write(dir.path().join("ko1@2026-01-01.html"), "пізніший").unwrap();
    let own_form = print(&c, &id, "ko1", Some(dir.path())).unwrap();
    assert!(own_form.own && own_form.html == "свій КО-010");

    // У проведеному ордері заборонені як збереження, так і скидання правок.
    assert!(printed.locked && own_form.locked);
    assert!(save_print(&c, &id, "ko1", "нова правка", None).is_err());
    assert!(reset_print(&c, &id, "ko1").is_err());
    // Імітуємо стан до проведення лише у вигаданому наборі даних тесту.
    let key = unhex(&id).unwrap();
    let set_status = "UPDATE t1 SET c6=?1 WHERE c0=?2";
    c.execute(set_status, (0, &key)).unwrap();
    assert!(!print(&c, &id, "ko1", None).unwrap().locked);
    save_print(&c, &id, "ko1", "виправлено", None).unwrap();
    let fixed = print(&c, &id, "ko1", None).unwrap();
    assert!(fixed.edited && !fixed.changed && fixed.html == "виправлено");
    assert!(save_print(&c, &id, "ko2", "чужа форма", None).is_err());
    reset_print(&c, &id, "ko1").unwrap();
    assert!(!print(&c, &id, "ko1", None).unwrap().edited);
    save_print(&c, &id, "ko1", "виправлено", None).unwrap();

    c.execute(set_status, (1, &key)).unwrap();
    let posted = print(&c, &id, "ko1", None).unwrap();
    assert!(posted.locked && posted.edited);
    assert_eq!(posted.current.as_deref(), Some(printed.html.as_str()));
    assert!(reset_print(&c, &id, "ko1").is_err());
    assert!(save_print(&c, &id, "ko1", "інший текст", None).is_err());

    // копіювання зливає розділену оплату в один рядок
    let copy = draft(&c, &id).unwrap();
    assert_eq!(copy.lines.len(), 1);
    assert_eq!(copy.lines[0].amount, "12,00");
    assert_eq!(copy.lines[0].ct.dims[1].value, "");
    assert_eq!(copy.lines[0].income, "b5a");

    // зміна переписує, а власний попередній платіж не вважається погашенням
    let mut edit = own(&c, &id).unwrap().unwrap();
    edit.lines[0].amount = "3".into();
    assert_eq!(save(&c, &edit).unwrap(), id);
    // перезапис документа правку лишає, але каже, що дані змінились
    let fixed = print(&c, &id, "ko1", None).unwrap();
    assert!(fixed.edited && fixed.changed && fixed.html == "виправлено");
    assert_eq!(document(&c, &id).unwrap().entries.len(), 1);
    assert_eq!(count(&c, "SELECT count(*) FROM t1"), 3);
    assert_eq!(count(&c, "SELECT rows FROM src_table WHERE id = 1"), 3);

    // Порожній документ не успадковує рахунків чи статті доходу.
    save(&c, &receipt("4")).unwrap();
    let empty = blank(&c, "ПриходныйКассовыйОрдер", "").unwrap();
    assert_eq!(empty.lines[0].amount, "");
    assert!(empty.lines[0].dt.account.is_empty());
    assert!(empty.lines[0].ct.account.is_empty());
    assert!(empty.lines[0].income.is_empty());
    assert!(empty.operation.is_empty() && empty.source.is_empty());
    assert!(empty.organization.is_empty() && empty.currency.is_empty());
    assert!(empty.lines[0].ct.dims.iter().all(|d| d.value.is_empty()));
    let last = document(&c, &id).unwrap();
    assert!(last.own && last.form.as_deref() == Some("ПриходныйКассовыйОрдер"));
    let added: String = c
        .query_row(
            "SELECT lower(hex(id)) FROM own_doc WHERE lower(hex(id)) <> ?1",
            [&id],
            |r| r.get(0),
        )
        .unwrap();
    delete(&c, &added).unwrap();

    // перенесені документи не змінюються
    assert!(delete(&c, "e5").is_err());
    let mut foreign = receipt("1");
    foreign.id = "e5".into();
    assert!(save(&c, &foreign).is_err());
    assert!(save(&c, &receipt("0")).is_err());

    delete(&c, &id).unwrap();
    assert_eq!(count(&c, "SELECT count(*) FROM print_edit"), 0);
    assert_eq!(count(&c, "SELECT count(*) FROM entry"), 2);
    assert_eq!(count(&c, "SELECT count(*) FROM t4"), 0);
    assert_eq!(count(&c, "SELECT count(*) FROM t1"), 2);
    assert!(own(&c, &id).unwrap().is_none());
}

/// Склад із двома партіями товару (вигадані дані).
fn with_stock(c: &Connection) {
    c.execute_batch(
        "CREATE TABLE t1 (c0,c1,c2,c3,c4); CREATE TABLE t2 (c0,c1,c2);
         CREATE TABLE t3 (c0,c1,c2,c3); CREATE TABLE t4 (c0,c1);
         INSERT INTO src_table VALUES
             (1,'Document1','СписаниеТоваров','Списання товарів','Документ',0),
             (2,'Acc2.ExtDim3','Хозрасчетный.ВидыСубконто','Рахунки: Види субконто','Таблична частина',3),
             (3,'Document1.VT4','СписаниеТоваров.Товары','Списання: Товари','Таблична частина',0),
             (4,'Reference5','Номенклатура','Номенклатура','Довідник',1);
         INSERT INTO src_column VALUES
             (1,0,'ID','ID','Посилання','ref',0), (1,1,'Date_Time','Date_Time','Дата','date',0),
             (1,2,'Number','Number','Номер','str',0), (1,3,'Fld1','Склад','Склад','ref',0),
             (1,4,'Fld2','СчетДт','Рахунок','ref',0),
             (2,0,'_Owner','_Owner','Власник','ref',0), (2,1,'LineNo','LineNo','Рядок','num',0),
             (2,2,'DimKind','DimKind','Вид','ref',0),
             (3,0,'_Owner','_Owner','Власник','ref',0), (3,1,'LineNo4','LineNo','Рядок','num',0),
             (3,2,'Fld3','Номенклатура','Товар','ref',0), (3,3,'Fld4','Количество','Кількість','num',3),
             (4,0,'ID','ID','Посилання','ref',0), (4,1,'Description','Description','Назва','str',0);
         INSERT INTO t2 VALUES (x'20',1,x'e0'), (x'20',2,x'd0'), (x'20',3,x'50');
         INSERT INTO t4 VALUES (x'11','Цвяхи');
         INSERT INTO settings VALUES ('субконто.e0','Номенклатура'), ('субконто.d0',''),
             ('субконто.50','Склады');
         INSERT INTO account VALUES (x'20','20','Товари',NULL,'20',0), (x'92','92','Витрати',NULL,'92',0);
         INSERT INTO ref VALUES (x'20','20'), (x'92','92'), (x'11','Цвяхи'), (x'51','Склад'),
             (x'a1','Партія 1'), (x'a2','Партія 2'), (x'e0','Номенклатура'), (x'd0','Партії'),
             (x'50','Склади');
         INSERT INTO entry (period,doc,line,dt,ct,amount,qty_dt,active) VALUES
             ('2025-02-01 12:00:00',x'a2',1,x'20',NULL,20000,10000,1),
             ('2025-01-01 12:00:00',x'a1',1,x'20',NULL,10000,10000,1);
         INSERT INTO entry_dim VALUES
             (x'a1',1,0,x'e0',x'11'), (x'a1',1,0,x'd0',x'a1'), (x'a1',1,0,x'50',x'51'),
             (x'a2',1,0,x'e0',x'11'), (x'a2',1,0,x'd0',x'a2'), (x'a2',1,0,x'50',x'51');",
    )
    .unwrap();
}

fn write_off(quantities: &[&str]) -> Input {
    Input {
        form: "СписаниеТоваров".into(),
        date: "2025-03-01".into(),
        goods: Some(Goods {
            warehouse: "b51".into(),
            expense: Side {
                account: "92".into(),
                ..Side::default()
            },
            rows: quantities
                .iter()
                .map(|q| Row {
                    item: "b11".into(),
                    account: "20".into(),
                    quantity: (*q).into(),
                    ..Row::default()
                })
                .collect(),
            ..Goods::default()
        }),
        ..Input::default()
    }
}

#[test]
fn goods_leave_by_fifo_and_the_closed_period_stays_closed() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("s.oblik");
    oblik_storage::create(&path).unwrap();
    let c = oblik_storage::open(&path).unwrap();
    with_stock(&c);

    let sums = |rows: &[CardRow]| -> Vec<(String, String)> {
        rows.iter()
            .map(|r| (r.credit_quantity.clone(), r.amount.clone()))
            .collect()
    };
    let pair = |q: &str, a: &str| (q.to_string(), a.to_string());
    // два рядки того самого товару не беруть ту саму партію двічі
    let rows = preview(&c, &write_off(&["4", "11"]), "").unwrap();
    assert_eq!(
        sums(&rows),
        [
            pair("4,000", "40,00"),
            pair("6,000", "60,00"),
            pair("5,000", "100,00")
        ]
    );
    assert!(rows[2].credit_analytics.contains("Партія 2"));

    let short = preview(&c, &write_off(&["21"]), "")
        .unwrap_err()
        .to_string();
    assert!(short.contains("лише 20,000"), "{short}");
    assert_eq!(count(&c, "SELECT count(*) FROM entry"), 2);

    let id = save(&c, &write_off(&["15"])).unwrap();
    assert_eq!(
        count(&c, "SELECT sum(amount) FROM entry WHERE ct = x'20'"),
        20000
    );
    let copy = draft(&c, &id).unwrap();
    assert_eq!(copy.goods.unwrap().rows[0].quantity, "15,000");
    // зміна бачить залишки без власного попереднього списання
    let mut edit = own(&c, &id).unwrap().unwrap();
    edit.goods.as_mut().unwrap().rows[0].quantity = "20".into();
    save(&c, &edit).unwrap();
    assert_eq!(count(&c, "SELECT count(*) FROM t3"), 1);

    set_lock(&c, "2025-03-31").unwrap();
    assert_eq!(lock(&c).unwrap(), "2025-03-31");
    assert!(delete(&c, &id).is_err());
    assert!(save(&c, &edit).is_err());
    set_lock(&c, "").unwrap();
    delete(&c, &id).unwrap();
    assert_eq!(count(&c, "SELECT count(*) FROM entry"), 2);
    assert_eq!(count(&c, "SELECT count(*) FROM t3"), 0);
}

/// Таблиця перенесеної бази: колонки — `назва:вид:знаків`.
fn table(c: &Connection, id: i64, name: &str, kind: &str, columns: &str) {
    c.execute(
        "INSERT INTO src_table VALUES (?1, 'T' || ?1, ?2, ?2, ?3, 0)",
        (id, name, kind),
    )
    .unwrap();
    let mut list = Vec::new();
    for (pos, column) in columns.split_whitespace().enumerate() {
        let mut part = column.split(':');
        let name = part.next().unwrap();
        let kind = part.next().unwrap_or("ref");
        let scale: i64 = part.next().map_or(0, |s| s.parse().unwrap());
        c.execute(
            "INSERT INTO src_column VALUES (?1, ?2, ?3, ?3, ?3, ?4, ?5)",
            (id, pos as i64, name, kind, scale),
        )
        .unwrap();
        list.push(format!("c{pos}"));
    }
    c.execute_batch(&format!("CREATE TABLE t{id} ({})", list.join(",")))
        .unwrap();
}

/// Один працівник з окладом 22 000, ставки та проводки (усе вигадане).
fn with_salary(c: &Connection) {
    let register = "Period:date Recorder LineNo:num Active:bool Организация";
    let pit = "ФизическоеЛицо НалоговыйПериод:date ДоходНДФЛ Налог:num:2 Доход:num:2";
    let tables: &[(&str, &str, &str)] = &[
        (
            "НачислениеЗарплаты",
            "Документ",
            "ID Date_Time:date Number:str Posted:bool Marked:bool Организация МесяцНачисления:date Комментарий:str ПредварительныйРасчет:bool",
        ),
        (
            "НачислениеЗарплаты.Начисления",
            "Таблична частина",
            "_Owner LineNo:num Сотрудник Начисление Размер:num:2 Результат:num:2 ОтработаноДней:num",
        ),
        ("НачислениеЗарплаты.НДФЛ", "Таблична частина", "_Owner LineNo:num ФизическоеЛицо ДоходНДФЛ Налог:num:2"),
        ("НачислениеЗарплаты.ВзносыФОТ", "Таблична частина", "_Owner LineNo:num ФизическоеЛицо Результат:num:2"),
        ("Начисления", "План видів розрахунку", "ID СпособРасчета ДоходНДФЛ ВидЕСВ СчетУчета СпособОтраженияВБухучете СтратегияОтраженияВУчете"),
        ("ВидыДоходовНДФЛ", "Довідник", "ID ВидСтавкиРезидента ОблагаетсяВоеннымСбором2021 СпособОтраженияВРеглУчете УчитыватьНСЛ:bool"),
        ("Сотрудники", "Довідник", "ID ФизическоеЛицо"),
        ("ТекущиеКадровыеДанныеСотрудников", "Регістр відомостей", "ГоловнаяОрганизация Сотрудник ТекущееПодразделение ТекущаяДолжность ДатаПриема:date ДатаУвольнения:date ТекущийВидЗанятости"),
        ("ТекущаяТарифнаяСтавкаСотрудников", "Регістр відомостей", "Сотрудник ТекущаяТарифнаяСтавка:num:2 ТекущаяКатегорияЕСВ"),
        ("СтавкиНДФЛ", "Регістр відомостей", "Period:date ВидСтавки Ставка:num:2"),
        ("ПараметрыКатегорийЕСВ", "Регістр відомостей", "Period:date Категория Вид ЕСВФОТ СвязаннаяКатегория"),
        ("ШкалаСтавокНалогов", "Регістр відомостей", "Period:date Налог Организация Ставка:num:4 СтатьяНалоговойДекларации"),
        ("ПределыСтраховыхВзносов", "Регістр відомостей", "Period:date ВидЕСВ Предел:num:2 МинимальнаяБаза:num:2"),
        ("МинимальнаяОплатаТруда", "Регістр відомостей", "Period:date Размер:num:2"),
        ("СпособыОтраженияЗарплатыВРеглУчете", "Довідник", "ID СчетДт СчетКт СубконтоКт1"),
    ];
    for (i, (name, kind, columns)) in tables.iter().enumerate() {
        table(c, 100 + i as i64, name, kind, columns);
    }
    let accumulation = [
        ("НачисленияУдержанияПоСотрудникам", "Сотрудник ФизическоеЛицо НачислениеУдержание ПериодДействия:date Сумма:num:2".to_string()),
        ("ВзаиморасчетыССотрудниками", "RecordKind:num ФизическоеЛицо СчетУчета ПериодВзаиморасчетов:date СуммаВзаиморасчетов:num:2 Ведомость КодОперации СпособВыплаты".into()),
        ("ВзаиморасчетыПоУдержаниям", "ФизическоеЛицо КодОперации СуммаВзаиморасчетов:num:2".into()),
        ("НДФЛПоСотрудникам", pit.into()),
        ("ВзаиморасчетыПоНДФЛ", "RecordKind:num Контрагент ПериодВзаиморасчетов:date НалоговыйПериод:date ДоходНДФЛ Налог:num:2 Доход:num:2".into()),
        ("ЕСВПоСотрудникам", "ФизическоеЛицо НалоговыйПериод:date СпособРасчета База:num:2 БазаДоначисление:num:2 Сумма:num:2".into()),
        ("ВзаиморасчетыПоВзносамВФонды", "RecordKind:num ФизическоеЛицо Налог СтатьяНалоговойДекларации ПериодВзаиморасчетов:date Сумма:num:6".into()),
    ];
    for (i, (name, columns)) in accumulation.iter().enumerate() {
        let columns = format!("{register} {columns}");
        table(c, 200 + i as i64, name, "Регістр накопичення", &columns);
    }
    let columns = format!("{register} Сотрудник CalcKind Результат:num:2");
    table(c, 300, "Начисления", "Регістр розрахунку", &columns);
    c.execute_batch(
        "INSERT INTO account VALUES (x'92','92','Адмінвитрати',NULL,'92',0),
             (x'66','661','Зарплата',NULL,'661',0), (x'65','651','ЄСВ',NULL,'651',0),
             (x'64','641','ПДФО',NULL,'641',0), (x'67','642','Збір',NULL,'642',0);
         INSERT INTO ref VALUES (x'a1','Підприємство'), (x'b1','Тестовий Працівник'), (x'b2','Тестова Особа'),
             (x'c1','Оклад'), (x'c2','По місячній тарифній ставці'), (x'c3','Як задано виду розрахунку'),
             (x'd1','Заробітна плата'), (x'd2','Основна ставка'), (x'd3','Військовий збір (зарплата)'),
             (x'd4','Ставка збору'), (x'e1','Основна зарплата'),
             (x'e2','Найманий працівник на загальних підставах'), (x'e3','ЄСВ на зарплату'),
             (x'f9','Основне місце роботи');
         INSERT INTO t100 VALUES (x'0d','2026-02-28 12:00:00','000001',1,0,x'a1','2026-02-01 00:00:00','',0);
         INSERT INTO t101 VALUES (x'0d',1,x'b1',x'c1',2200000,2200000,20);
         INSERT INTO t104 VALUES (x'c1',x'c2',x'd1',x'e1',x'66',x'f1',x'c3');
         INSERT INTO t105 VALUES (x'd1',x'd2',x'd3',x'f2',0), (x'd3',x'd4',NULL,x'f3',0);
         INSERT INTO t106 VALUES (x'b1',x'b2');
         INSERT INTO t107 VALUES (x'a1',x'b1',NULL,NULL,'2020-01-01 00:00:00','0001-01-01 00:00:00',x'f9');
         INSERT INTO t108 VALUES (x'b1',2200000,x'e2');
         INSERT INTO t109 VALUES ('2016-01-01 00:00:00',x'd2',18), ('2024-12-01 00:00:00',x'd4',5);
         INSERT INTO t110 VALUES ('2016-01-01 00:00:00',x'e2',x'e1',x'e3',NULL);
         INSERT INTO t111 VALUES ('2016-01-01 00:00:00',x'e3',NULL,2200,NULL);
         INSERT INTO t112 VALUES ('2026-01-01 00:00:00',x'e1',17294000,864700);
         INSERT INTO t113 VALUES ('2026-01-01 00:00:00',864700);
         INSERT INTO t114 VALUES (x'f1',x'92',x'66',NULL), (x'f2',NULL,x'64',NULL), (x'f3',NULL,x'67',NULL);
         INSERT INTO t200 VALUES ('2026-02-01 00:00:00',x'0d',1,1,x'a1',x'b1',x'b2',x'c1','2026-02-01 00:00:00',2200000);",
    )
    .unwrap();
}

#[test]
fn salary_is_filled_recalculated_posted_and_removed() {
    let (_dir, c) = base();
    with_salary(&c);
    let mut input = blank(&c, "НачислениеЗарплаты", "").unwrap();
    input.date = "2026-03-31".into();
    let filled = salary_count(&c, &input, true).unwrap();
    // воєнний стан: свята не вихідні, тож у березні 2026 — 22 робочі дні
    assert_eq!((filled.norm_days, filled.norm_hours), (22, 176));
    assert_eq!(filled.accruals.len(), 1);
    assert_eq!(filled.accruals[0].result, "22\u{a0}000,00");
    let taxes: Vec<&str> = filled.pit.iter().map(|p| p.tax.as_str()).collect();
    assert_eq!(taxes, ["3\u{a0}960,00", "1\u{a0}100,00"]);
    assert_eq!(filled.esv[0].amount, "4\u{a0}840,00");
    assert!(filled.warnings.is_empty(), "{:?}", filled.warnings);

    // виправлена вручну сума лишається, повторне заповнення рядок не дублює
    let mut edited = filled.clone();
    edited.accruals[0].auto = false;
    edited.accruals[0].result = "11000".into();
    input.salary = Some(edited);
    let again = salary_count(&c, &input, true).unwrap();
    assert_eq!(again.accruals.len(), 1);
    assert_eq!(again.pit[0].tax, "1\u{a0}980,00");

    // записується лише перераховане
    let mut stale = filled.clone();
    stale.accruals[0].days = 11;
    stale.accruals[0].hours = 88;
    input.salary = Some(stale);
    assert!(save(&c, &input).is_err());

    let own_entries = "SELECT count(*) FROM entry WHERE note IN
        ('Нараховано зарплата','Нараховано ЄСВ на ФОП','Утримано ПДФО','Утримано військовий збір')";
    input.salary = Some(salary_count(&c, &input, false).unwrap());
    let id = save(&c, &input).unwrap();
    assert_eq!(count(&c, own_entries), 4);
    assert_eq!(
        count(&c, "SELECT sum(amount) FROM entry WHERE dt = x'92'"),
        1_100_000 + 242_000
    );
    assert_eq!(count(&c, "SELECT count(*) FROM t101"), 2);
    assert_eq!(count(&c, "SELECT count(*) FROM t203"), 2);

    // зміна записаного документа не враховує його власні рухи двічі
    let mut stored = own(&c, &id).unwrap().unwrap();
    stored.salary = Some(salary_count(&c, &stored, false).unwrap());
    save(&c, &stored).unwrap();
    assert_eq!(count(&c, own_entries), 4);

    delete(&c, &id).unwrap();
    assert_eq!(count(&c, own_entries), 0);
    assert_eq!(count(&c, "SELECT count(*) FROM t101"), 1);
    assert_eq!(count(&c, "SELECT count(*) FROM t200"), 1);
    assert_eq!(count(&c, "SELECT count(*) FROM t203"), 0);
}

#[test]
fn journal_filters_by_accounts_text_and_amount() {
    let (_dir, c) = base();
    let all = |debit: &str, credit: &str, search: &str| {
        let filter = JournalFilter {
            debit: debit.into(),
            credit: credit.into(),
            search: search.into(),
            ..JournalFilter::default()
        };
        journal(&c, "2026-01-01", "2026-01-31", &filter, 0).unwrap()
    };
    // неактивні та проводки поза періодом не показуються
    assert_eq!(all("", "", "").total, 3);
    assert_eq!(all("", "", "").sum, "33,00");
    // субрахунки входять у рахунок
    assert_eq!(all("30", "", "").total, 1);
    assert_eq!(all("", "30", "").total, 1);
    assert_eq!(all("30", "70", "").rows[0].amount, "25,50");
    assert_eq!(all("", "", "покуп").total, 1);
    assert_eq!(all("", "", "документ").total, 2);
    assert_eq!(all("", "", "0,50").total, 1);
    assert!(journal(
        &c,
        "2026-01-01",
        "2026-01-31",
        &JournalFilter {
            debit: "999".into(),
            ..JournalFilter::default()
        },
        0
    )
    .is_err());
}

/// Відомості, види виплат, округлення та видатковий касовий ордер (усе вигадане).
fn with_sheets(c: &Connection) {
    let head = "ID Date_Time:date NumberPrefix:date Number:str Posted:bool Marked:bool Организация ПериодРегистрации:date Подразделение СпособВыплаты Округление СуммаПоДокументу:num:2 Ответственный КраткийСоставДокумента:str ВводНачальныхДанных:bool Комментарий:str";
    let sheet = "ВедомостьНаВыплатуЗарплатыВКассу";
    table(c, 400, sheet, "Документ", head);
    let parts = [
        ("Зарплата", "_Owner LineNo:num ФизическоеЛицо КВыплате:num:2 Авторасчет:bool"),
        ("ЗарплатаПодробно", "_Owner LineNo:num ФизическоеЛицо Сотрудник ПериодВзаиморасчетов:date СчетУчета КВыплате:num:2 СуммаГрязными:num:2 СуммаОкругления:num:2"),
        ("НДФЛ", "_Owner LineNo:num Контрагент ПериодВзаиморасчетов:date НалоговыйПериод:date ДоходНДФЛ Доход:num:2 Налог:num:2"),
        ("ВзносыФОТ", "_Owner LineNo:num Налог СтатьяНалоговойДекларации ПериодВзаиморасчетов:date Сумма:num:6"),
        ("ФизическиеЛица", "_Owner LineNo:num ФизическоеЛицо"),
    ];
    for (i, (name, columns)) in parts.iter().enumerate() {
        let name = format!("{sheet}.{name}");
        table(c, 401 + i as i64, &name, "Таблична частина", columns);
    }
    table(c, 410, "ВидыВыплат", "Довідник", "ID Description:str");
    table(
        c,
        411,
        "СпособыОкругленияПриВыплатеЗарплаты",
        "Довідник",
        "ID Точность:num:2 ВБольшуюСторону:bool",
    );
    table(c, 412, "РасходныйКассовыйОрдер", "Документ", "ID Date_Time:date NumberPrefix:date Number:str Posted:bool Marked:bool ВидОперации Организация СуммаДокумента:num:2 ВалютаДокумента СчетКасса СчетОрганизации СтатьяДвиженияДенежныхСредств ДокументОснование Комментарий:str");
    table(
        c,
        413,
        "РасходныйКассовыйОрдер.ВыплатаЗаработнойПлаты",
        "Таблична частина",
        "_Owner LineNo:num Ведомость СуммаКВыплате:num:2 СчетУчета",
    );
    c.execute_batch(
        "INSERT INTO account VALUES (x'31','301c','Каса',NULL,'301c',0);
         UPDATE account SET code = '301' WHERE id = x'02';
         INSERT INTO ref VALUES (x'91','Чергова виплата'), (x'92','Аванс (за попереднім розрахунком)'),
             (x'93','Виплата'), (x'94','Перенесення копійок на наступний місяць'),
             (x'95','До 10 копійок'), (x'96','Виплата заробітної плати по відомостях');
         INSERT INTO t410 VALUES (x'91','Чергова виплата'), (x'92','Аванс (за попереднім розрахунком)');
         INSERT INTO t411 VALUES (x'95',10,0);
         INSERT INTO t201 (c0,c1,c2,c3,c4,c9,c11) VALUES
             ('2020-01-01 00:00:00',x'00ff',1,1,x'a1','2020-01-01 00:00:00',x'93'),
             ('2020-01-01 00:00:00',x'00ff',2,1,x'a1','2020-01-01 00:00:00',x'94');",
    )
    .unwrap();
}

#[test]
fn sheet_takes_the_debt_and_the_cash_order_pays_it() {
    let (_dir, c) = base();
    with_salary(&c);
    with_sheets(&c);
    let mut accrual = blank(&c, "НачислениеЗарплаты", "").unwrap();
    accrual.date = "2026-03-31".into();
    let mut filled = salary_count(&c, &accrual, true).unwrap();
    filled.accruals[0].auto = false;
    filled.accruals[0].result = "10000,55".into();
    accrual.salary = Some(filled);
    accrual.salary = Some(salary_count(&c, &accrual, false).unwrap());
    save(&c, &accrual).unwrap();

    let mut input = blank(&c, "ВедомостьНаВыплатуЗарплатыВКассу", "").unwrap();
    input.date = "2026-04-03".into();
    input.sheet = Some(Sheet {
        month: "2026-03".into(),
        rounding: "b95".into(),
        ..Sheet::default()
    });
    let sheet = sheet_count(&c, &input, true).unwrap();
    assert_eq!(sheet.rows.len(), 1);
    // 10 000,55 − 1 800,10 − 500,03 = 7 700,42; виплачується з точністю до 10 копійок
    let row = &sheet.rows[0];
    assert_eq!(row.due, "7\u{a0}700,42");
    assert_eq!(row.amount, "7\u{a0}700,40");
    assert_eq!(row.rounding, "0,02");
    let taxes: Vec<&str> = sheet.taxes.iter().map(|t| t.tax.as_str()).collect();
    assert_eq!(taxes, ["1\u{a0}800,10", "500,03"]);

    // виплата частини: податки пропорційно
    let mut half = sheet.clone();
    half.rows[0].auto = false;
    half.rows[0].amount = "3850,21".into();
    input.sheet = Some(half);
    let half = sheet_count(&c, &input, false).unwrap();
    assert_eq!(half.taxes[0].tax, "900,05");

    input.sheet = Some(sheet);
    let id = save(&c, &input).unwrap();
    // залишок боргу за березень закрито, дві копійки перейшли на квітень
    let left = |month: &str| {
        count(
            &c,
            &format!(
                "SELECT sum(CASE c5 WHEN 1 THEN -c9 ELSE c9 END) FROM t201 WHERE c8 = '{month} 00:00:00'"
            ),
        )
    };
    assert_eq!((left("2026-03-01"), left("2026-04-01")), (0, 2));
    // повторно виплачувати нема чого
    let mut again = blank(&c, "ВедомостьНаВыплатуЗарплатыВКассу", "").unwrap();
    again.date = "2026-04-04".into();
    again.sheet = Some(Sheet {
        month: "2026-03".into(),
        ..Sheet::default()
    });
    assert!(sheet_count(&c, &again, true).unwrap().rows.is_empty());

    let mut order = blank(&c, "РасходныйКассовыйОрдер", "96").unwrap();
    order.date = "2026-04-05".into();
    let list = unpaid_sheets(&c, &order).unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].amount, "7\u{a0}700,40");
    let mut payout = order.payout.clone().expect("виплата за відомостями");
    assert!(save(&c, &order).is_err());
    payout.sheets = vec![list[0].value.clone()];
    order.payout = Some(payout);
    let paid = save(&c, &order).unwrap();
    assert_eq!(
        count(&c, "SELECT sum(amount) FROM entry WHERE note = 'Виплата зарплати' AND dt = x'66' AND ct = x'02'"),
        770_040
    );
    assert!(unpaid_sheets(&c, &order_without_id(&order))
        .unwrap()
        .is_empty());
    // двічі одну відомість не виплатити
    assert!(save(&c, &order).is_err());
    assert!(draft(&c, &paid).is_err());

    delete(&c, &paid).unwrap();
    assert_eq!(count(&c, "SELECT count(*) FROM t413"), 0);
    delete(&c, &id).unwrap();
    assert_eq!(left("2026-03-01"), 770_042);
    assert_eq!(count(&c, "SELECT count(*) FROM t402"), 0);
}

fn order_without_id(input: &Input) -> Input {
    Input {
        id: String::new(),
        ..input.clone()
    }
}

#[test]
fn advance_sheet_takes_taxes_off_the_preliminary_accrual() {
    let (_dir, c) = base();
    with_salary(&c);
    with_sheets(&c);
    c.execute_batch(
        "INSERT INTO t100 VALUES (x'1a','2026-03-13 12:00:00','000002',1,0,x'a1','2026-03-01 00:00:00','',1);
         INSERT INTO t101 VALUES (x'1a',1,x'b1',x'c1',1000000,1000000,10);",
    )
    .unwrap();
    let mut input = blank(&c, "ВедомостьНаВыплатуЗарплатыВКассу", "").unwrap();
    input.date = "2026-03-14".into();
    input.sheet = Some(Sheet {
        month: "2026-03".into(),
        kind: "advance".into(),
        rounding: "b95".into(),
        ..Sheet::default()
    });
    let sheet = sheet_count(&c, &input, true).unwrap();
    assert_eq!(sheet.rows.len(), 1);
    assert_eq!(sheet.rows[0].gross, "10\u{a0}000,00");
    assert_eq!(sheet.rows[0].amount, "7\u{a0}700,00");
    assert_eq!(sheet.funds[0].amount, "2\u{a0}200,00");
    input.sheet = Some(sheet);
    save(&c, &input).unwrap();
    // той самий аванс удруге не виплачується
    let mut again = input.clone();
    again.id = String::new();
    again.number = String::new();
    again.date = "2026-03-15".into();
    let second = sheet_count(&c, &again, true).unwrap();
    assert!(second.rows.is_empty());
    assert!(!second.warnings.is_empty());
}

fn change(section: &str, series: &str, was: &str, since: &str, values: &[&str]) -> PolicyChange {
    PolicyChange {
        section: section.into(),
        series: series.into(),
        was: was.into(),
        since: since.into(),
        values: values.iter().map(|v| v.to_string()).collect(),
    }
}

#[test]
fn a_new_rate_works_only_from_its_date() {
    let (_dir, c) = base();
    with_salary(&c);
    let pit = |c: &Connection, date: &str| {
        let mut input = blank(c, "НачислениеЗарплаты", "").unwrap();
        input.date = date.into();
        salary_count(c, &input, true).unwrap().pit[0].tax.clone()
    };
    assert_eq!(pit(&c, "2026-03-31"), "3\u{a0}960,00");

    // ряди ставок ПДФО: вибирається той, що з основною ставкою
    let first = policy(&c, "pit", "").unwrap();
    let series = first
        .series
        .iter()
        .map(|s| s.value.clone())
        .find(|s| policy(&c, "pit", s).unwrap().rows[0].values[0] == "18")
        .unwrap();
    policy_save(&c, &change("pit", &series, "", "2026-04-01", &["19"])).unwrap();
    assert_eq!(pit(&c, "2026-03-31"), "3\u{a0}960,00");
    assert_eq!(pit(&c, "2026-04-30"), "4\u{a0}180,00");

    let history = policy(&c, "pit", &series).unwrap();
    let periods: Vec<(&str, &str, &str)> = history
        .rows
        .iter()
        .map(|r| (r.since.as_str(), r.till.as_str(), r.shown[0].as_str()))
        .collect();
    assert_eq!(
        periods,
        [("2026-04-01", "", "19"), ("2016-01-01", "2026-03-31", "18")]
    );
    let rate = |date: &str| {
        policy_applied(&c, date)
            .unwrap()
            .into_iter()
            .find(|a| a.title == "ПДФО та військовий збір" && a.value != "5 %")
            .map(|a| (a.value, a.since, a.till))
            .unwrap()
    };
    assert_eq!(
        rate("2026-03-31"),
        ("18 %".into(), "2016-01-01".into(), "2026-03-31".into())
    );
    assert_eq!(rate("2026-04-01").0, "19 %");
    assert!(policy_save(&c, &change("pit", &series, "", "2027-01-01", &["18,5"])).is_err());

    // та сама дата вдруге не приймається; закритий період не змінюється
    assert!(policy_save(&c, &change("pit", &series, "", "2026-04-01", &["20"])).is_err());
    set_lock(&c, "2026-04-30").unwrap();
    assert!(policy_save(&c, &change("pit", &series, "", "2026-04-15", &["20"])).is_err());
    assert!(policy_delete(&c, "pit", &series, "2026-04-01").is_err());
    set_lock(&c, "").unwrap();
    policy_delete(&c, "pit", &series, "2026-04-01").unwrap();
    assert_eq!(pit(&c, "2026-04-30"), "3\u{a0}960,00");
    // з єдиним записом зник би весь ряд
    assert!(policy_delete(&c, "pit", &series, "2016-01-01").is_err());
}

#[test]
fn own_history_and_martial_law_keep_their_periods() {
    let (_dir, c) = base();
    let vat = policy(&c, "vat", "").unwrap();
    assert_eq!(vat.rows.len(), 1);
    assert_eq!(
        (vat.rows[0].since.as_str(), &vat.rows[0].values[0]),
        ("", &"20".to_string())
    );
    policy_save(&c, &change("vat", "", "", "2027-01-01", &["22", "7", "14"])).unwrap();
    policy_save(&c, &change("vat", "", "", "2028-01-01", &["23,50", "", ""])).unwrap();
    let vat = policy(&c, "vat", "").unwrap();
    let periods: Vec<(&str, &str, &str)> = vat
        .rows
        .iter()
        .map(|r| (r.since.as_str(), r.till.as_str(), r.values[0].as_str()))
        .collect();
    assert_eq!(
        periods,
        [
            ("2028-01-01", "", "23,5"),
            ("2027-01-01", "2027-12-31", "22"),
            ("", "2026-12-31", "20")
        ]
    );
    // виправлення запису з перенесенням дати
    policy_save(
        &c,
        &change("vat", "", "2028-01-01", "2029-01-01", &["24", "", ""]),
    )
    .unwrap();
    assert_eq!(policy(&c, "vat", "").unwrap().rows[0].since, "2029-01-01");
    policy_delete(&c, "vat", "", "2029-01-01").unwrap();
    assert_eq!(policy(&c, "vat", "").unwrap().rows.len(), 2);
    assert!(policy_save(&c, &change("vat", "", "", "2030-01-01", &["x", "", ""])).is_err());

    policy_save(
        &c,
        &change("martial", "", "2022-02-24", "2022-02-24", &["2026-06-01"]),
    )
    .unwrap();
    let martial = policy(&c, "martial", "").unwrap();
    assert_eq!(
        (
            martial.rows[0].since.as_str(),
            martial.rows[0].till.as_str()
        ),
        ("2022-02-24", "2026-06-01")
    );
    policy_delete(&c, "martial", "", "2022-02-24").unwrap();
    assert!(policy(&c, "martial", "").unwrap().rows.is_empty());
}

fn mark(date: &str, code: &str, hours: &str) -> Mark {
    Mark {
        employee: "bb1".into(),
        date: date.into(),
        code: code.into(),
        hours: hours.into(),
        night: String::new(),
        evening: String::new(),
        overtime: String::new(),
    }
}

#[test]
fn timesheet_follows_the_regime_and_feeds_the_salary() {
    let (_dir, c) = base();
    with_salary(&c);
    let employee = |c: &Connection| timesheet(c, "2026-03").unwrap().rows.remove(0);
    let row = employee(&c);
    // воєнний стан: свята не вихідні
    assert_eq!((row.plan_days, row.plan_hours.as_str()), (22, "176"));
    assert_eq!((row.worked_days, row.missing), (0, 22));
    assert_eq!(row.days[0].plan, "");
    assert_eq!(row.days[1].plan, "8");

    // змінний графік 2/2 по 12 годин з 1 березня
    let mut shifts = Regime {
        since: "2026-03-01".into(),
        kind: "cycle".into(),
        hours: vec!["12".into()],
        work: 2,
        rest: 2,
        period: 0,
    };
    regime_save(&c, "bb1", "", &shifts).unwrap();
    assert!(regime_save(&c, "bb1", "", &shifts).is_err());
    let row = employee(&c);
    assert_eq!((row.plan_days, row.plan_hours.as_str()), (16, "192"));
    let planned: Vec<&str> = row.days[..5].iter().map(|d| d.plan.as_str()).collect();
    assert_eq!(planned, ["12", "12", "", "", "12"]);
    // попередній місяць лишається п'ятиденним
    assert_eq!(timesheet(&c, "2026-02").unwrap().rows[0].plan_days, 20);
    shifts.since = "2026-04-01".into();
    regime_save(&c, "bb1", "2026-03-01", &shifts).unwrap();
    regime_delete(&c, "bb1", "2026-04-01").unwrap();
    assert!(regimes(&c, "bb1").unwrap().is_empty());

    let filled = |c: &Connection| {
        let mut input = blank(c, "НачислениеЗарплаты", "").unwrap();
        input.date = "2026-03-31".into();
        salary_count(c, &input, true).unwrap()
    };
    timesheet_mark(&c, &mark("2026-03-02", "В", "")).unwrap();
    let partial = filled(&c);
    assert_eq!(partial.accruals[0].days, 22);
    assert!(partial.warnings.iter().any(|w| w.contains("не повністю")));

    // графік переноситься лише в порожні дні: відпустка лишається
    assert_eq!(timesheet_fill(&c, "2026-03", "").unwrap(), 21);
    assert_eq!(timesheet_fill(&c, "2026-03", "").unwrap(), 0);
    timesheet_mark(&c, &mark("2026-03-03", "Р", "4,5")).unwrap();
    let row = employee(&c);
    assert_eq!(
        (row.worked_days, row.worked_hours.as_str(), row.missing),
        (21, "164,5", 0)
    );
    assert_eq!(
        (row.absences[0].group.as_str(), row.absences[0].days),
        ("8-10", 1)
    );
    assert!(!row.days[2].planned && row.days[3].planned);
    let salary = filled(&c);
    assert_eq!(
        (salary.accruals[0].days, salary.accruals[0].hours),
        (21, 165)
    );
    assert_eq!(salary.accruals[0].result, "21\u{a0}000,00");
    assert!(salary.warnings.iter().any(|w| w.contains("окремо")));

    // повністю відпрацьований графік оплачується повністю
    timesheet_mark(&c, &mark("2026-03-02", "Р", "")).unwrap();
    timesheet_mark(&c, &mark("2026-03-03", "Р", "8")).unwrap();
    let salary = filled(&c);
    assert_eq!(salary.accruals[0].days, 22);
    assert!(salary.warnings.is_empty(), "{:?}", salary.warnings);

    set_lock(&c, "2026-03-31").unwrap();
    assert!(timesheet_mark(&c, &mark("2026-03-02", "", "")).is_err());
    set_lock(&c, "").unwrap();
    timesheet_mark(&c, &mark("2026-03-02", "", "")).unwrap();
    assert_eq!(employee(&c).missing, 1);
    assert!(timesheet_mark(&c, &mark("2026-03-07", "РВ", "")).is_err());
    assert!(timesheet_mark(&c, &mark("2026-03-04", "Р", "25")).is_err());
}

#[test]
fn long_unpaid_leave_is_marked_and_not_paid() {
    let (_dir, c) = base();
    with_salary(&c);
    let leave = |since: &str, till: &str| Leave {
        since: since.into(),
        till: till.into(),
        code: "НА".into(),
        basis: "заява".into(),
        order: 0,
    };
    let filled = |c: &Connection, month_end: &str| {
        let mut input = blank(c, "НачислениеЗарплаты", "").unwrap();
        input.date = month_end.into();
        salary_count(c, &input, true).unwrap()
    };
    // відмітки з графіка, зроблені раніше, відсутність замінює
    timesheet_fill(&c, "2026-03", "").unwrap();
    leave_save(&c, "bb1", "", &leave("2026-03-16", "")).unwrap();
    let row = timesheet(&c, "2026-03").unwrap().rows.remove(0);
    assert_eq!((row.worked_days, row.plan_days, row.missing), (10, 22, 0));
    assert_eq!(
        (row.absences[0].group.as_str(), row.absences[0].days),
        ("18", 16)
    );
    assert!(row.days[15].period && row.days[15].code == "НА");
    let salary = filled(&c, "2026-03-31");
    assert_eq!(salary.accruals[0].days, 10);
    assert_eq!(salary.accruals[0].result, "10\u{a0}000,00");

    // без кінцевої дати триває й далі: наступного місяця рядка немає
    let april = filled(&c, "2026-04-30");
    assert!(april.accruals.is_empty());
    assert!(april.warnings.iter().any(|w| w.contains("не працював")));
    assert_eq!(timesheet_fill(&c, "2026-04", "").unwrap(), 0);

    assert!(leave_save(&c, "bb1", "", &leave("2026-05-01", "2026-05-10")).is_err());
    // у закритому періоді проміжок не змінюється, а закінчити його пізніше можна
    set_lock(&c, "2026-04-30").unwrap();
    assert!(leave_delete(&c, "bb1", "2026-03-16").is_err());
    assert!(leave_save(&c, "bb1", "2026-03-16", &leave("2026-03-16", "2026-04-15")).is_err());
    leave_save(&c, "bb1", "2026-03-16", &leave("2026-03-16", "2026-05-31")).unwrap();
    set_lock(&c, "").unwrap();
    // без жодної відмітки дні після відсутності беруться з графіка
    leave_save(&c, "bb1", "2026-03-16", &leave("2026-04-01", "2026-04-10")).unwrap();
    assert_eq!(filled(&c, "2026-04-30").accruals[0].days, 14);
    leave_delete(&c, "bb1", "2026-04-01").unwrap();
    assert!(leaves(&c, "bb1").unwrap().is_empty());
}

#[test]
fn hr_orders_drive_timesheet_salary_and_print() {
    let (_dir, c) = base();
    with_salary(&c);
    let order = |kind: &str, since: &str, till: &str| Order {
        kind: kind.into(),
        date: "2026-02-27".into(),
        basis: "заява".into(),
        items: vec![OrderItem {
            employee: "bb1".into(),
            since: since.into(),
            till: till.into(),
            ..OrderItem::default()
        }],
        ..Order::default()
    };
    let rows = |month_end: &str| {
        let mut input = blank(&c, "НачислениеЗарплаты", "").unwrap();
        input.date = month_end.into();
        salary_count(&c, &input, true).unwrap().accruals.len()
    };
    timesheet_fill(&c, "2026-03", "").unwrap();
    let id = order_save(&c, &order("unpaid", "2026-03-01", "2026-03-31")).unwrap();
    assert_eq!(crate::order(&c, id).unwrap().number, "1");
    let row = timesheet(&c, "2026-03").unwrap().rows.remove(0);
    assert_eq!((row.worked_days, row.missing), (0, 0));
    assert_eq!(rows("2026-03-31"), 0);
    // той самий строк удруге не можна ні наказом, ні вручну
    assert!(order_save(&c, &order("annual", "2026-03-10", "2026-03-20")).is_err());
    let manual = Leave {
        since: "2026-03-05".into(),
        till: "2026-03-06".into(),
        code: "НА".into(),
        basis: String::new(),
        order: 0,
    };
    assert!(leave_save(&c, "bb1", "", &manual).is_err());
    assert_eq!(leaves(&c, "bb1").unwrap()[0].order, id);

    // продовження: проєкт на квітень, записується окремо
    let renewed = order_renew(&c, "2026-03").unwrap();
    assert_eq!(
        (renewed.number.as_str(), renewed.date.as_str()),
        ("2", "2026-03-31")
    );
    assert_eq!(
        (
            renewed.items[0].since.as_str(),
            renewed.items[0].till.as_str()
        ),
        ("2026-04-01", "2026-04-30")
    );
    order_save(&c, &renewed).unwrap();
    assert!(order_renew(&c, "2026-03").is_err());
    assert_eq!(rows("2026-04-30"), 0);

    let printed = print(&c, &format!("hr:{id}"), "order", None).unwrap();
    assert!(printed
        .html
        .contains("Про надання відпустки без збереження"));
    assert!(printed
        .html
        .contains("з 01 березня 2026 р. по 31 березня 2026 р."));
    assert!(!printed.html.contains("<img"));
    logo_set(&c, "data:image/png;base64,AAAA").unwrap();
    assert!(logo_set(&c, "data:image/png;base64,\"><script>").is_err());
    let printed = print(&c, &format!("hr:{id}"), "order", None).unwrap();
    assert!(printed.html.starts_with("<p class=\"logo\"><img"));
    save_print(&c, &format!("hr:{id}"), "order", "<p>інакше</p>", None).unwrap();
    assert!(
        print(&c, &format!("hr:{id}"), "order", None)
            .unwrap()
            .edited
    );

    // закритий період
    set_lock(&c, "2026-03-31").unwrap();
    assert!(order_delete(&c, id).is_err());
    set_lock(&c, "").unwrap();

    // звільнення прибирає людину з наступних місяців
    order_save(&c, &order("dismiss", "2026-05-15", "")).unwrap();
    assert_eq!(timesheet(&c, "2026-05").unwrap().rows.len(), 1);
    assert!(timesheet(&c, "2026-06").unwrap().rows.is_empty());
    assert_eq!(rows("2026-06-30"), 0);
    assert!(order_save(&c, &order("dismiss", "2026-07-15", "")).is_err());

    order_delete(&c, id).unwrap();
    assert_eq!(orders(&c, "").unwrap().rows.len(), 2);
}

#[test]
fn hiring_creates_an_employee_seen_by_timesheet_and_salary() {
    let (_dir, c) = base();
    with_salary(&c);
    table(
        &c,
        400,
        "ФизическиеЛица",
        "Довідник",
        "ID Marked:bool Folder:bool Description:str ФИО:str ДатаРождения:date КодПоДРФО:str",
    );
    table(
        &c,
        401,
        "Должности",
        "Довідник",
        "ID Marked:bool Description:str",
    );
    let rows = |c: &Connection| {
        let mut input = blank(c, "НачислениеЗарплаты", "").unwrap();
        input.date = "2026-03-31".into();
        salary_count(c, &input, true).unwrap()
    };
    let mut hire = Order {
        kind: "hire".into(),
        date: "2026-02-27".into(),
        basis: "заява".into(),
        items: vec![OrderItem {
            name: "Нова  Людина Тестівна".into(),
            since: "2026-03-02".into(),
            tax_code: "1234567890".into(),
            position: "комірник".into(),
            salary: "9000".into(),
            ..OrderItem::default()
        }],
        ..Order::default()
    };
    hire.items[0].tax_code = "12".into();
    assert!(order_save(&c, &hire).is_err());
    hire.items[0].tax_code = "1234567890".into();
    let id = order_save(&c, &hire).unwrap();
    let saved = order(&c, id).unwrap();
    assert_eq!(saved.items[0].name, "Нова Людина Тестівна");
    assert_eq!(timesheet(&c, "2026-03").unwrap().rows.len(), 2);
    let filled = rows(&c);
    let new = filled
        .accruals
        .iter()
        .find(|a| a.employee == saved.items[0].employee)
        .unwrap();
    assert_eq!(
        (new.from.as_str(), new.size.as_str()),
        ("2026-03-02", "9\u{a0}000,00")
    );
    // той самий податковий номер удруге — лише через вибір особи
    assert!(order_save(
        &c,
        &Order {
            id: 0,
            number: String::new(),
            ..hire.clone()
        }
    )
    .is_err());

    // виправлення зберігає того самого працівника
    let mut changed = saved.clone();
    changed.items[0].salary = "9500".into();
    order_save(&c, &changed).unwrap();
    assert_eq!(
        order(&c, id).unwrap().items[0].employee,
        saved.items[0].employee
    );
    assert_eq!(timesheet(&c, "2026-03").unwrap().rows.len(), 2);
    let printed = print(&c, &format!("hr:{id}"), "order", None).unwrap().html;
    assert!(printed.contains("Про прийняття на роботу"));
    assert!(printed.contains("Нова Людина Тестівна, комірник"));
    assert!(printed.contains("посадовий оклад 9500 грн"));

    // поки про працівника є інші дані, прийняття не вилучити
    leave_save(
        &c,
        &saved.items[0].employee,
        "",
        &Leave {
            since: "2026-03-10".into(),
            till: "2026-03-11".into(),
            code: "НА".into(),
            basis: String::new(),
            order: 0,
        },
    )
    .unwrap();
    assert!(order_delete(&c, id).is_err());
    leave_delete(&c, &saved.items[0].employee, "2026-03-10").unwrap();
    order_delete(&c, id).unwrap();
    assert_eq!(timesheet(&c, "2026-03").unwrap().rows.len(), 1);
}

#[test]
fn timesheet_prints_in_three_views() {
    let (_dir, c) = base();
    with_salary(&c);
    timesheet_fill(&c, "2026-03", "").unwrap();
    let html = |form: &str| print(&c, "ts:2026-03", form, None).unwrap().html;
    let workbook = time_xlsx(&c, "2026-03").unwrap();
    assert!(workbook.starts_with(b"PK\x03\x04"));
    assert!(workbook.windows(10).any(|w| w == b"<v>176</v>"));
    if let Some(path) = std::env::var_os("OBLIK_TEST_TIME_XLSX") {
        std::fs::write(path, workbook).unwrap();
    }
    let p5 = html("p5");
    assert!(p5.contains("Типова форма № П-5") && p5.contains("Тестовий Працівник"));
    // чотири рядки на людину: години й позначення двох половин місяця
    assert_eq!(p5.matches("<td rowspan=\"4\" class=\"who\">").count(), 1);
    assert!(!p5.contains("без відмітки"));
    assert!(html("grid").contains("Табель за Березень 2026 р."));
    let summary = html("summary");
    assert!(summary.contains("Разом осіб: 1") && summary.contains("<td>176</td>"));
    assert!(print(&c, "ts:2026-03", "інша", None).is_err());
}

#[test]
fn own_data_moves_into_a_freshly_imported_base() {
    let people = |c: &Connection| {
        table(
            c,
            400,
            "ФизическиеЛица",
            "Довідник",
            "ID Marked:bool Folder:bool Description:str ФИО:str ДатаРождения:date КодПоДРФО:str",
        );
        table(
            c,
            401,
            "Должности",
            "Довідник",
            "ID Marked:bool Description:str",
        );
    };
    // стара база з власними даними і дві «наново завантажені»
    let make = || {
        let (dir, c) = base();
        with_salary(&c);
        people(&c);
        (dir, c)
    };
    let (old_dir, old) = make();
    let hire = Order {
        kind: "hire".into(),
        date: "2026-02-27".into(),
        items: vec![OrderItem {
            name: "Нова Людина Тестівна".into(),
            since: "2026-03-02".into(),
            tax_code: "1234567890".into(),
            position: "комірник".into(),
            salary: "9000".into(),
            ..OrderItem::default()
        }],
        ..Order::default()
    };
    let id = order_save(&old, &hire).unwrap();
    let hired = order(&old, id).unwrap().items[0].employee.clone();
    timesheet_fill(&old, "2026-03", "").unwrap();
    let away = Leave {
        since: "2026-03-23".into(),
        till: String::new(),
        code: "НА".into(),
        basis: String::new(),
        order: 0,
    };
    leave_save(&old, &hired, "", &away).unwrap();
    set_lock(&old, "2026-01-31").unwrap();
    let marks = |c: &Connection| -> i64 {
        c.query_row("SELECT count(*) FROM timesheet", [], |r| r.get(0))
            .unwrap()
    };
    let preset = ("Cash".to_owned(), None, Some("{}".to_owned()));
    report_presets(&old, Some(preset)).unwrap();
    let archived = vec![vec!["a".to_owned(), "1,00".to_owned()]];
    let kept = archive_save(&old, "Архів", "{}", &archived).unwrap();
    let before = marks(&old);
    drop(old);
    let old_path = old_dir.path().join("a.oblik");

    let (new_dir, new) = make();
    drop(new);
    let new_path = new_dir.path().join("a.oblik");
    let report = transfer(&old_path, &new_path).unwrap();
    assert!(report.skipped.is_empty(), "{:?}", report.skipped);
    assert!(std::path::Path::new(&report.backup).is_file());
    let new = oblik_storage::open(&new_path).unwrap();
    assert_eq!(report_presets(&new, None).unwrap()[0].0, "Cash");
    assert_eq!(archive_rows(&new, kept).unwrap().rows, archived);
    let moved = order(&new, id).unwrap();
    assert_eq!(moved.items[0].employee, hired);
    assert!(!moved.items[0].linked);
    assert_eq!(marks(&new), before);
    assert_eq!(lock(&new).unwrap(), "2026-01-31");
    assert_eq!(timesheet(&new, "2026-03").unwrap().rows.len(), 2);
    drop(new);
    // удруге в ту саму базу не переноситься
    std::fs::remove_file(&report.backup).unwrap();
    assert!(transfer(&old_path, &new_path).is_err());
    assert!(transfer(&old_path, &old_path).is_err());

    // того самого працівника вже ввели в 1С: дані переходять на нього, а не створюють другого
    let (third_dir, third) = make();
    third
        .execute_batch(
            "INSERT INTO t400 (c0, c1, c2, c3, c6) VALUES (x'99', 0, 1, 'Нова Людина Тестівна', '1234567890');",
        )
        .unwrap();
    let staff: i64 = third
        .query_row(
            "SELECT id FROM src_table WHERE name = 'Сотрудники'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    third
        .execute_batch(&format!(
            "INSERT INTO t{staff} (c0, c1) VALUES (x'98', x'99'); INSERT INTO ref VALUES (x'98', 'Нова Людина Тестівна');"
        ))
        .unwrap();
    drop(third);
    let third_path = third_dir.path().join("a.oblik");
    let report = transfer(&old_path, &third_path).unwrap();
    let third = oblik_storage::open(&third_path).unwrap();
    let moved = order(&third, id).unwrap();
    assert!(moved.items[0].linked, "{:?}", report.skipped);
    assert_eq!(moved.items[0].employee, "b98");
    let own: i64 = third
        .query_row(
            "SELECT count(*) FROM timesheet WHERE employee = x'98'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(own > 0);
    // вилучення такого наказу не чіпає записів 1С
    order_delete(&third, id).unwrap();
    let left: i64 = third
        .query_row(
            &format!("SELECT count(*) FROM t{staff} WHERE c0 = x'98'"),
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(left, 1);
}

#[test]
fn transfer_order_changes_salary_from_its_date() {
    let (_dir, c) = base();
    with_salary(&c);
    table(
        &c,
        401,
        "Должности",
        "Довідник",
        "ID Marked:bool Description:str",
    );
    let filled = |c: &Connection, date: &str| {
        let mut input = blank(c, "НачислениеЗарплаты", "").unwrap();
        input.date = date.into();
        salary_count(c, &input, true).unwrap()
    };
    let before = filled(&c, "2026-03-31").accruals;
    assert_eq!(before.len(), 1);
    let employee = before[0].employee.clone();
    let mut order_in = Order {
        kind: "transfer".into(),
        date: "2026-03-10".into(),
        items: vec![OrderItem {
            employee: employee.clone(),
            since: "2026-03-16".into(),
            ..OrderItem::default()
        }],
        ..Order::default()
    };
    // нічого не змінюється — наказу немає з чого скласти
    assert!(order_save(&c, &order_in).is_err());
    order_in.items[0].position = "старший комірник".into();
    order_in.items[0].salary = "44000".into();
    let id = order_save(&c, &order_in).unwrap();

    let rows = filled(&c, "2026-03-31").accruals;
    let shown: Vec<_> = rows
        .iter()
        .map(|a| {
            (
                a.from.as_str(),
                a.to.as_str(),
                a.size.as_str(),
                a.days,
                a.result.as_str(),
            )
        })
        .collect();
    assert_eq!(
        shown,
        [
            (
                "2026-03-01",
                "2026-03-15",
                "22\u{a0}000,00",
                10,
                "10\u{a0}000,00"
            ),
            (
                "2026-03-16",
                "2026-03-31",
                "44\u{a0}000,00",
                12,
                "24\u{a0}000,00"
            ),
        ]
    );
    // наступні місяці — цілі за новим окладом
    assert_eq!(filled(&c, "2026-04-30").accruals[0].size, "44\u{a0}000,00");
    assert_eq!(
        timesheet(&c, "2026-03").unwrap().rows[0].position,
        "старший комірник"
    );
    let html = print(&c, &format!("hr:{id}"), "order", None).unwrap().html;
    assert!(html.contains("Про переведення"));
    assert!(html.contains("на посаду «старший комірник», посадовий оклад 44000 грн"));
    order_delete(&c, id).unwrap();
    assert_eq!(filled(&c, "2026-03-31").accruals.len(), 1);
}

#[test]
fn accrual_on_an_old_record_of_the_person_is_not_repeated() {
    let (_dir, c) = base();
    with_salary(&c);
    let fill = || {
        let mut input = blank(&c, "НачислениеЗарплаты", "").unwrap();
        input.date = "2026-03-31".into();
        salary_count(&c, &input, true).unwrap()
    };
    assert_eq!(fill().accruals.len(), 1);
    // колишній запис тієї самої особи (b2), на який помилково нараховано березень
    let id = |name: &str| -> i64 {
        c.query_row("SELECT id FROM src_table WHERE name = ?1", [name], |r| {
            r.get(0)
        })
        .unwrap()
    };
    let (staff, current, accrued) = (
        id("Сотрудники"),
        id("ТекущиеКадровыеДанныеСотрудников"),
        id("НачисленияУдержанияПоСотрудникам"),
    );
    c.execute_batch(&format!(
        "INSERT INTO t{staff} (c0, c1) VALUES (x'a9', x'b2');
         INSERT INTO t{current} (c1, c4, c5) VALUES (x'a9', '2019-01-01 00:00:00', '2020-01-01 00:00:00');
         INSERT INTO t{accrued} (c0, c1, c3, c5, c7, c8, c9) VALUES ('2026-03-05 00:00:00', x'7e', 1, x'a9', x'c1', '2026-03-01 00:00:00', 100);"
    ))
    .unwrap();
    let again = fill();
    assert!(again.accruals.is_empty(), "{:?}", again.accruals.len());
    assert!(again
        .warnings
        .iter()
        .any(|w| w.contains("закритий кадровий запис")));
}

#[test]
fn orders_load_from_a_table_once() {
    let (_dir, c) = base();
    with_salary(&c);
    let name: String = c
        .query_row("SELECT text FROM ref WHERE id = x'b1'", [], |r| r.get(0))
        .unwrap();
    let table = format!(
        "\u{feff}вид;номер;дата;працівник;з;по;підстава\n\
         unpaid;7;27.02.2026;{name};01.03.2026;31.03.2026;заява\n\
         unpaid;8;27.02.2026;Немає Такої Особи;01.03.2026;;\n\
         unpaid;9;27.02.2026;{name};раніше;;\n\
         dismiss;10;01.06.2019;{name};01.06.2019;;"
    );
    let first = orders_load(&c, &table).unwrap();
    assert_eq!((first.orders, first.known), (1, 0), "{:?}", first.skipped);
    assert_eq!(first.skipped.len(), 3);
    assert_eq!(timesheet(&c, "2026-03").unwrap().rows[0].worked_days, 0);
    assert_eq!(timesheet(&c, "2026-03").unwrap().rows[0].days[1].code, "НА");
    let again = orders_load(&c, &table).unwrap();
    assert_eq!((again.orders, again.known), (0, 1));
    assert!(orders_load(&c, "інше\n").is_err());
}

#[test]
fn extra_pay_rates_follow_policy_dates() {
    use crate::surcharge::Rates;
    let (_dir, c) = base();
    assert_eq!(Rates::at(&c, "2026-12-01").unwrap(), Rates::default());
    policy_save(
        &c,
        &change("extra_pay", "", "", "2027-01-01", &["25", "5", "250"]),
    )
    .unwrap();
    assert_eq!(Rates::at(&c, "2026-12-31").unwrap(), Rates::default());
    let later = Rates::at(&c, "2027-03-01").unwrap();
    assert_eq!(
        (later.night, later.evening, later.overtime),
        (2500, 500, 25000)
    );
}

#[test]
fn summed_accounting_is_optional_and_counts_overtime_over_the_period() {
    let (_dir, c) = base();
    with_salary(&c);
    timesheet_fill(&c, "2026-03", "").unwrap();
    timesheet_mark(&c, &mark("2026-03-03", "Р", "16")).unwrap();
    // за замовчуванням облік звичайний, нічого не рахується
    assert_eq!(
        timesheet(&c, "2026-03").unwrap().rows[0].period_overtime,
        ""
    );
    let mut regime = Regime {
        since: "2026-01-01".into(),
        period: 5,
        ..Regime::default()
    };
    assert!(regime_save(&c, "bb1", "", &regime).is_err());
    regime.period = 3;
    regime_save(&c, "bb1", "", &regime).unwrap();
    // норма 22 дні по 8 год, відпрацьовано на 8 год більше
    assert_eq!(
        timesheet(&c, "2026-03").unwrap().rows[0].period_overtime,
        "8"
    );
}

#[test]
fn journal_csv_has_header_plain_amounts_and_follows_the_filter() {
    let (_dir, c) = base();
    let csv = |debit: &str| {
        let filter = JournalFilter {
            debit: debit.into(),
            ..JournalFilter::default()
        };
        crate::journal_csv(&c, "2026-01-01", "2026-01-31", &filter).unwrap()
    };
    let all = csv("");
    assert!(all.starts_with("\u{feff}Дата;Документ;Дт;"));
    assert_eq!(all.lines().count(), 4);
    assert!(all.contains(";25,50;"), "{all}");
    assert_eq!(csv("30").lines().count(), 2);
}

#[test]
fn correspondence_groups_pairs_and_matches_the_journal_sum() {
    let (_dir, c) = base();
    let filter = JournalFilter::default();
    let pairs = crate::journal_correspondence(&c, "2026-01-01", "2026-01-31", &filter).unwrap();
    assert_eq!(pairs.iter().map(|p| p.count).sum::<usize>(), 3);
    // за спаданням суми
    assert!(pairs.windows(2).all(|w| w[0].sum.len() >= w[1].sum.len()));
    let cash = JournalFilter {
        debit: "30".into(),
        ..JournalFilter::default()
    };
    let only = crate::journal_correspondence(&c, "2026-01-01", "2026-01-31", &cash).unwrap();
    assert_eq!(only.len(), 1);
    assert_eq!(
        (only[0].debit.as_str(), only[0].sum.as_str()),
        ("301", "25,50")
    );
}

#[test]
fn journal_filters_sorts_groups_and_finds_problems() {
    let (_dir, c) = base();
    c.execute_batch(
        "INSERT INTO entry (period,doc,line,dt,ct,amount,active) VALUES
             ('2026-01-10 10:00:00',NULL,1,x'02',x'03',700,1),
             ('2026-01-11 10:00:00',x'bb',3,x'02',x'02',100,1),
             ('2026-01-12 10:00:00',x'bb',4,x'02',x'03',0,1),
             ('2026-01-13 10:00:00',x'bb',5,x'03',x'02',-300,1);
         INSERT INTO src_table VALUES (9,'Document9','Реалізація','Реалізація','Документ',1);",
    )
    .unwrap();
    crate::links::ensure(&c).unwrap();
    c.execute("INSERT OR REPLACE INTO object VALUES (x'bb', 9)", [])
        .unwrap();
    let all = |f: &JournalFilter| crate::journal(&c, "2026-01-01", "2026-01-31", f, 0).unwrap();
    // межі суми
    let f = JournalFilter {
        min: "7".into(),
        max: "30".into(),
        ..Default::default()
    };
    let amounts: Vec<String> = all(&f).rows.into_iter().map(|r| r.amount).collect();
    assert_eq!(amounts, ["7,00", "25,50", "7,00"]);
    // сортування за сумою за спаданням
    let f = JournalFilter {
        sort: "amount".into(),
        desc: true,
        ..Default::default()
    };
    assert_eq!(all(&f).rows[0].amount, "25,50");
    // вид документа й проводки без документа
    let f = JournalFilter {
        kind: "9".into(),
        ..Default::default()
    };
    assert!(all(&f).rows.iter().all(|r| r.document == "Документ №1"));
    let f = JournalFilter {
        kind: "none".into(),
        ..Default::default()
    };
    assert_eq!(all(&f).total, 1);
    // контрагент лише в аналітиці
    let f = JournalFilter {
        party: "покупець".into(),
        ..Default::default()
    };
    assert_eq!(all(&f).total, 1);
    // підозрілі
    let p: std::collections::HashMap<_, _> =
        crate::journal_problems(&c, "2026-01-01", "2026-01-31")
            .unwrap()
            .into_iter()
            .collect();
    assert_eq!(
        (p["zero"], p["same"], p["nodoc"], p["storno"]),
        (1, 1, 1, 1)
    );
    // зведення: сума груп = сума журналу
    for by in ["debit", "credit", "month", "kind", "document"] {
        let groups = crate::journal_groups(
            &c,
            "2026-01-01",
            "2026-01-31",
            &JournalFilter::default(),
            by,
        )
        .unwrap();
        assert_eq!(
            groups.iter().map(|g| g.count).sum::<usize>(),
            all(&JournalFilter::default()).total,
            "{by}"
        );
    }
    let kinds = crate::journal_groups(
        &c,
        "2026-01-01",
        "2026-01-31",
        &JournalFilter::default(),
        "kind",
    )
    .unwrap();
    assert!(kinds.iter().any(|g| g.title == "Реалізація"));
    assert!(crate::journal(
        &c,
        "2026-01-01",
        "2026-01-31",
        &JournalFilter {
            problem: "x".into(),
            ..Default::default()
        },
        0
    )
    .is_err());
}

#[test]
fn journal_search_understands_several_words_accounts_and_amounts() {
    let (_dir, c) = base();
    let found = |text: &str| {
        let f = JournalFilter {
            search: text.into(),
            ..JournalFilter::default()
        };
        crate::journal(&c, "2026-01-01", "2026-01-31", &f, 0)
            .unwrap()
            .total
    };
    // усі слова мають знайтися (документ №1 і покупець — різні місця одного рядка)
    assert_eq!(found("документ покупець"), 1);
    assert_eq!(found("документ немає"), 0);
    // рахунки й межі суми в самому пошуку
    assert_eq!(found("дт:30"), 1);
    assert_eq!(found("кт:30"), 1);
    assert_eq!(found("dt:30 ct:70"), 1);
    assert_eq!(found(">5"), 2);
    assert_eq!(found("<1"), 1);
    assert_eq!(found("5..30"), 2);
    assert_eq!(found("дт:30 >100"), 0);
    // слово, що не вдалося розібрати як суму, лишається словом
    assert_eq!(found(">слово"), 0);
    // рахунок, якого немає, — зрозуміла помилка
    let f = JournalFilter {
        search: "дт:999".into(),
        ..JournalFilter::default()
    };
    assert!(crate::journal(&c, "2026-01-01", "2026-01-31", &f, 0).is_err());
}

#[test]
fn journal_filters_by_organization() {
    let (_dir, c) = base();
    c.execute_batch(
        "UPDATE entry SET org = x'0a' WHERE doc = x'bb'; UPDATE entry SET org = x'0b' WHERE doc = x'dd';
         INSERT INTO ref VALUES (x'0a', 'Перше підприємство'), (x'0b', 'Друге підприємство');",
    )
    .unwrap();
    let count = |org: &str| {
        let f = JournalFilter {
            org: org.into(),
            ..JournalFilter::default()
        };
        crate::journal(&c, "2026-01-01", "2026-01-31", &f, 0)
            .unwrap()
            .total
    };
    assert_eq!(
        (count("0a"), count("0b"), count("none"), count("")),
        (2, 1, 0, 3)
    );
    let orgs = crate::journal_groups(
        &c,
        "2026-01-01",
        "2026-01-31",
        &JournalFilter::default(),
        "org",
    )
    .unwrap();
    assert_eq!(
        orgs.iter().map(|g| g.title.as_str()).collect::<Vec<_>>(),
        ["Перше підприємство", "Друге підприємство"]
    );
}

#[test]
fn negative_cash_requires_confirmation_and_rolls_back_before_retry() {
    let (_dir, c) = base();
    with_forms(&c);
    c.execute(
        "UPDATE src_table SET name='РасходныйКассовыйОрдер' WHERE id=1",
        [],
    )
    .unwrap();
    let mut order = blank(&c, "РасходныйКассовыйОрдер", "").unwrap();
    order.date = "2026-01-20".into();
    order.lines[0].dt.account = "70".into();
    order.lines[0].ct.account = "30".into();
    order.lines[0].amount = "3".into();
    let (id, first) = save_checked(&c, &order, "").unwrap();
    assert!(id.is_empty() && !first.is_empty());
    assert_eq!(count(&c, "SELECT count(*) FROM own_doc"), 0);
    assert_eq!(count(&c, "SELECT count(*) FROM entry WHERE ct=x'30'"), 0);
    order.lines[0].amount = "4".into();
    let (id, second) = save_checked(&c, &order, &first).unwrap();
    assert!(id.is_empty() && second != first);
    let (id, message) = save_checked(&c, &order, &second).unwrap();
    assert!(!id.is_empty() && message.is_empty());
    assert_eq!(count(&c, "SELECT count(*) FROM own_doc"), 1);
    assert_eq!(count(&c, "SELECT count(*) FROM entry WHERE ct=x'30'"), 1);
}

#[test]
fn esv_review_keeps_months_companies_and_corrections_separate() {
    let (_dir, c) = base();
    table(
        &c,
        912,
        "ЕСВПоСотрудникам",
        "Регістр накопичення",
        "Period:date Active:bool Организация СтатьяНалоговойДекларации ТипНачисления:num \
         БазаВзноса:num:2 Сумма:num:2 БазаДоначисление:num:2 РезультатДоначисление:num:2",
    );
    c.execute_batch(
        "INSERT INTO t912 VALUES
         ('2026-02-01',1,'A','a',0,10000,2200,1000,220),
         ('2026-02-28 23:59:59',1,'A','a',0,5000,1100,NULL,NULL),
         ('2026-02-03',1,'A','a',3,-100,-22,0,0),
         ('2026-02-03',1,'B','a',0,100,22,0,0),
         ('2026-02-03',1,'A','b',0,100,22,0,0),
         ('2026-02-03',0,'A','a',0,100,22,0,0),
         ('2026-03-01',1,'A','a',0,100,22,0,0);",
    )
    .unwrap();
    let rows = esv_review(&c, "2026-02").unwrap();
    assert_eq!(rows.len(), 4);
    assert_eq!(rows[0].records, 2);
    assert_eq!(rows[0].base, scaled(14000, 2));
    assert_eq!(rows[0].contribution, scaled(3080, 2));
    assert_eq!(rows[0].total, scaled(3300, 2));
    let workbook = esv_xlsx(&c, "2026-02").unwrap();
    if let Some(path) = std::env::var_os("OBLIK_TEST_ESV_XLSX") {
        std::fs::write(path, workbook).unwrap();
    }
    assert_eq!(rows[1].total, scaled(-22, 2));
    assert!(esv_review(&c, "2026-04").unwrap().is_empty());
    assert!(esv_review(&c, "2026-13").is_err());
    c.execute(
        "UPDATE src_column SET scale = 6 WHERE table_id = 912 AND name = 'Сумма'",
        [],
    )
    .unwrap();
    c.execute("UPDATE t912 SET c6 = c6 * 10000", []).unwrap();
    assert_eq!(esv_review(&c, "2026-02").unwrap()[0].total, scaled(3300, 2));
    c.execute("UPDATE src_column SET scale=0 WHERE table_id=912", [])
        .unwrap();
    assert!(esv_review(&c, "2026-02").is_err());
}

#[test]
fn stock_and_settlements_are_scoped_to_one_organization() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("stock.oblik");
    oblik_storage::create(&path).unwrap();
    let c = oblik_storage::open(&path).unwrap();
    with_stock(&c);
    c.execute_batch("UPDATE entry SET org = x'01' WHERE doc = x'a1'")
        .unwrap();
    let mut goods = write_off(&["10"]);
    assert_eq!(preview(&c, &goods, "").unwrap()[0].amount, "200,00");
    goods.organization = "01".into();
    assert_eq!(preview(&c, &goods, "").unwrap()[0].amount, "100,00");
    c.execute_batch("UPDATE entry SET tax_dt=x'aa' WHERE doc=x'a1'")
        .unwrap();
    assert!(preview(&c, &goods, "").is_err());
    goods.goods.as_mut().unwrap().rows[0].tax = "baa".into();
    assert_eq!(preview(&c, &goods, "").unwrap()[0].amount, "100,00");
    goods.goods.as_mut().unwrap().rows[0].quantity = "11".into();
    assert!(preview(&c, &goods, "").is_err());

    let path = dir.path().join("debt.oblik");
    oblik_storage::create(&path).unwrap();
    let c = oblik_storage::open(&path).unwrap();
    with_forms(&c);
    c.execute_batch("UPDATE entry SET org = x'02'").unwrap();
    let mut payment = receipt("17");
    assert_eq!(preview(&c, &payment, "").unwrap().len(), 1);
    payment.organization = "01".into();
    assert_eq!(preview(&c, &payment, "").unwrap().len(), 1);
    payment.organization = "02".into();
    assert_eq!(preview(&c, &payment, "").unwrap().len(), 3);
}

#[test]
fn order_numbers_separate_year_kind_and_company_without_renumbering() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("numbers.oblik");
    oblik_storage::create(&path).unwrap();
    let c = oblik_storage::open(&path).unwrap();
    let cols = "ID Организация Date_Time:date НомерОрдера:str Marked:bool Posted:bool";
    table(&c, 1, "ПриходныйКассовыйОрдер", "Документ", cols);
    table(&c, 2, "РасходныйКассовыйОрдер", "Документ", cols);
    c.execute_batch(
        "INSERT INTO ref VALUES (x'aa','A'),(x'bb','B');
         INSERT INTO t1 VALUES
         (x'01',x'aa','2025-01-01','001',0,1),
         (x'02',x'aa','2025-01-02','1',0,0),
         (x'03',x'aa','2025-01-03','2',1,1),
         (x'04',x'aa','2025-03-04','5',0,1),
         (x'05',x'aa','2025-04-01','5a',0,1),
         (x'06',x'aa','2026-01-01','1',0,1),
         (x'07',x'bb','2025-01-02','1',0,1);
         INSERT INTO t2 SELECT * FROM t1 WHERE c0=x'01';",
    )
    .unwrap();
    let before = c.total_changes();
    let groups = check_orders(&c, "2025").unwrap();
    assert_eq!(groups.len(), 3);
    assert_eq!(groups[0].checked, 4);
    let alerts = &groups[0].findings;
    assert_eq!(alerts.len(), 4);
    assert_eq!(alerts[0].issue, "invalid");
    assert_eq!(alerts[1].number, "001");
    assert_eq!(alerts[2].id, "02");
    assert_eq!(alerts[3].number, "2–4");
    assert!(groups[1].findings.is_empty());
    assert!(groups[2].findings.is_empty());
    assert_eq!(c.total_changes(), before);
}

#[test]
fn closing_review_keeps_old_balances_and_does_not_post() {
    let (_dir, c) = base();
    c.execute_batch(
        "INSERT INTO account VALUES
         (x'91','911','Цех',NULL,'911',0), (x'79','791','Результат',NULL,'791',0);
         INSERT INTO ref VALUES (x'fa','А'),(x'fb','Б');
         UPDATE entry SET org=x'fa';
         INSERT INTO entry (org,period,doc,line,dt,ct,amount,active) VALUES
         (x'fb','2024-12-31',x'10',1,x'79',x'03',75,1),
         (x'fb','2026-01-31 23:59:59',x'11',1,x'91',x'02',120,1);",
    )
    .unwrap();
    let before = c.total_changes();
    let rows = closing_review(&c, "2026-01", false).unwrap();
    assert_eq!(rows.len(), 4);
    assert_eq!(rows[0].company, "А");
    assert_eq!(rows[0].target, "791");
    assert_eq!(rows[0].cells, ["", "100,00", "0,50", "25,50", "", "125,00"]);
    assert_eq!(rows[1].company, "Б");
    assert_eq!(rows[1].cells[5], "0,75");
    assert_eq!(rows[2].cells[0], "0,75");
    assert_eq!(rows[2].cells[4], "0,75");
    assert_eq!(rows[3].target, "");
    let with_91 = closing_review(&c, "2026-01", true).unwrap();
    assert_eq!(with_91[3].target, "791");
    assert_eq!(with_91[3].cells[2], "1,20");
    let workbook = closing_xlsx(&c, "2026-01", true).unwrap();
    if let Some(path) = std::env::var_os("OBLIK_TEST_CLOSING_XLSX") {
        std::fs::write(path, workbook).unwrap();
    }
    assert!(closing_review(&c, "2026-13", false).is_err());
    assert_eq!(c.total_changes(), before);
}

#[test]
fn company_scope_follows_balance_card_and_analytics() {
    let (_dir, c) = base();
    c.execute_batch(
        "UPDATE entry SET org=x'aa' WHERE doc=x'aa' OR (doc=x'bb' AND line=1);
         UPDATE entry_dim SET kind=x'11' WHERE doc=x'bb';
         INSERT INTO ref VALUES (x'aa','A'),(x'11','Вид');",
    )
    .unwrap();
    let from = "2026-01-01";
    let to = "2026-01-31";
    assert_eq!(ledger_companies(&c).unwrap().len(), 2);
    let a = trial_balance_for(&c, from, to, "aa").unwrap();
    let b = trial_balance_for(&c, from, to, "-").unwrap();
    assert_eq!(a.total_kopecks, [10000, 10000, 2550, 2550, 12550, 12550]);
    assert_eq!(b.total_kopecks, [0, 0, 50, 50, 50, 50]);
    let card = account_card_for(&c, "01", from, to, None, 0, "aa").unwrap();
    assert_eq!(card.total, 1);
    assert_eq!(card.rows[0].amount, "25,50");
    assert_eq!(analytics_kinds_for(&c, "03", "aa").unwrap().len(), 1);
    assert!(analytics_kinds_for(&c, "03", "-").unwrap().is_empty());
    let by = analytics_for(&c, "03", "11", from, to, "aa").unwrap();
    assert_eq!(by.total_kopecks, [0, 10000, 0, 2550, 0, 12550]);
    assert!(trial_balance_for(&c, from, to, "zz").is_err());
}

#[test]
fn review_shows_missing_days_and_a_manual_mark_during_leave() {
    let (_dir, c) = base();
    with_salary(&c);
    let row = || timesheet(&c, "2026-03").unwrap().rows.remove(0);
    assert!(row().days[0].checks.is_empty());
    assert_eq!(row().days[1].checks.len(), 1);
    timesheet_fill(&c, "2026-03", "bb1").unwrap();
    assert!(row().days[1].checks.is_empty());
    let leave = Leave {
        since: "2026-03-02".into(),
        till: "2026-03-02".into(),
        code: "НА".into(),
        basis: String::new(),
        order: 0,
    };
    leave_save(&c, "bb1", "", &leave).unwrap();
    assert!(row().days[1].period);
    let mark = Mark {
        employee: "bb1".into(),
        date: leave.since,
        code: "Р".into(),
        hours: "6".into(),
        night: String::new(),
        evening: String::new(),
        overtime: String::new(),
    };
    timesheet_mark(&c, &mark).unwrap();
    let current = row();
    assert_eq!(current.days[1].checks.len(), 2);
    assert_eq!(current.days[1].hours, "6");
    let mut input = blank(&c, "НачислениеЗарплаты", "").unwrap();
    input.date = "2026-03-31".into();
    let salary = salary_count(&c, &input, true).unwrap();
    assert!(salary.warnings.iter().any(|w| w.contains("суперечливі")));
}

#[test]
fn report_in_one_base_matches_both_sides_of_journal() {
    let (_dir, c) = base();
    let from = "2026-01-01";
    let to = "2026-01-31";
    let rows = account_turnovers(&c, &["01".into()], from, to, None).unwrap();
    assert_eq!(rows.len(), 2);
    for row in rows {
        let mut filter = JournalFilter::default();
        if row.debit {
            filter.debit = "30".into();
        } else {
            filter.credit = "30".into();
        }
        let check = journal(&c, from, to, &filter, 0).unwrap();
        let pairs = journal_correspondence(&c, from, to, &filter).unwrap();
        assert_eq!(pairs.len(), 1);
        assert_eq!(pairs[0].sum, check.sum);
        if row.debit {
            assert_eq!(pairs[0].credit, "70");
            assert_eq!(row.entry.credit_account_link.as_deref(), Some("03"));
        } else {
            assert_eq!(pairs[0].debit, "70");
            assert_eq!(row.entry.debit_account_link.as_deref(), Some("03"));
        }
        assert_eq!(check.sum, money(row.kopecks.parse().unwrap()));
        assert_eq!(row.entry.id, check.rows[0].id);
        assert_eq!(row.month, "2026-01");
    }
    c.execute_batch(
        "UPDATE entry_dim SET kind=x'11';
         WITH RECURSIVE n(i) AS (VALUES(3) UNION ALL SELECT i+1 FROM n WHERE i<205)
         INSERT INTO entry (period,doc,line,dt,ct,amount,active)
         SELECT '2026-01-21 12:00:00',x'bb',i,x'02',x'02',1,1 FROM n;",
    )
    .unwrap();
    let rows = account_turnovers(&c, &["01".into()], from, to, None).unwrap();
    assert_eq!(rows.len(), 408);
    let overlap = ["01".into(), "02".into(), "02".into()];
    let both = account_turnovers(&c, &overlap, from, to, None).unwrap();
    assert_eq!(both.len(), rows.len());
    let all = ["01".into(), "03".into()];
    let combined = account_turnovers(&c, &all, from, to, None).unwrap();
    assert_eq!(combined.len(), 410);
    let mut sides = [0_i64; 2];
    for item in combined {
        sides[usize::from(!item.debit)] += item.kopecks.parse::<i64>().unwrap();
    }
    assert_eq!(sides, [2803, 2803]);
    let income = account_turnovers(&c, &["03".into()], from, to, Some("11")).unwrap();
    assert_eq!(income[0].group_title, "Покупець");
    assert_eq!(income[1].group_id, "n");
    if let Some(path) = std::env::var_os("OBLIK_TEST_CLOSING_XLSX") {
        let mut cells = vec![
            vec!["Report".into(), "".into(), "".into()],
            vec!["Document".into(), "Debit".into(), "Credit".into()],
        ];
        let mut totals = [0_i64; 2];
        for row in rows {
            let side = usize::from(!row.debit);
            let value = row.kopecks.parse::<i64>().unwrap();
            totals[side] += value;
            let mut line = vec![row.entry.document, String::new(), String::new()];
            line[side + 1] = money(value);
            cells.push(line);
        }
        assert_eq!(totals, [2753, 253]);
        cells.push(vec!["Total".into(), money(totals[0]), money(totals[1])]);
        let target = std::path::PathBuf::from(path).with_file_name("sample-report.xlsx");
        std::fs::write(target, turnover_xlsx(&cells).unwrap()).unwrap();
    }
    assert!(turnover_xlsx(&[]).is_err());
    let line = vec!["=1+1".into(), "25,50".into(), "0,50".into()];
    let bytes = turnover_xlsx(&[line.clone(), line.clone(), line]).unwrap();
    let xml = String::from_utf8_lossy(&bytes);
    assert!(xml.contains("<v>25.50</v>"));
    assert!(xml.contains("<v>0.50</v>"));
    assert!(!xml.contains("<f>"));
}

#[test]
fn register_report_reads_filtered_rows_without_editing_records() {
    let (_dir, c) = base();
    with_document(&c);
    c.execute_batch(
        "CREATE TABLE t4 (c0,c1);
         INSERT INTO src_table VALUES (4,'InfoRg4','Тариф','Тариф','Регістр відомостей',1);
         INSERT INTO src_column VALUES (4,0,'Period','Period','Період','date',0),
             (4,1,'Fld5','Тариф','Тариф','num',2);
         INSERT INTO t4 VALUES ('2026-01-01 00:00:00',700);
         WITH RECURSIVE n(i) AS (VALUES(1) UNION ALL SELECT i+1 FROM n WHERE i<201)
         INSERT INTO t3 SELECT '2026-01-20 00:00:00',x'bb',i FROM n;",
    )
    .unwrap();
    // Одноразову побудову покажчика посилань виконуємо до вимірювання.
    oblik_storage::objects(&c).unwrap();
    let before = c.total_changes();
    let filter = Filter {
        from: "2026-01-01".into(),
        to: "2026-01-31".into(),
        ..Filter::default()
    };
    let info = table_rows(&c, 4, &filter, 0).unwrap();
    assert_eq!(info.rows, [["01.01.2026", "7,00"]]);
    let last = table_rows(&c, 3, &filter, 1).unwrap();
    assert_eq!(last.total, 202);
    assert_eq!(last.rows.len(), 2);
    assert_eq!(last.documents[1].as_deref(), Some("bb"));
    let book = register_xlsx(&c, 3, &filter).unwrap();
    assert!(register_xlsx(&c, 1, &filter).is_err());
    assert_eq!(before, c.total_changes());
    let params = r#"{"source":"register"}"#;
    let kept = archive_register(&c, 3, &filter, "Продажі", params).unwrap();
    assert!(archive_register(&c, 1, &filter, "", params).is_err());
    let copy = archive_rows(&c, kept).unwrap();
    assert_eq!(
        (copy.rows.len(), copy.rows[0][0].as_str()),
        (204, "Продажі")
    );
    let listed = report_archive(&c).unwrap();
    assert_eq!(
        (listed[0].lines, listed[0].source.as_str()),
        (204, "register")
    );
    if let Some(path) = std::env::var_os("OBLIK_TEST_CLOSING_XLSX") {
        let file = std::path::PathBuf::from(path).with_file_name("sample-register.xlsx");
        std::fs::write(file, book).unwrap();
    }
}

#[test]
fn report_variants_are_local_and_check_previous_value() {
    let (_dir, c) = base();
    let (_other, other) = base();
    let add = ("A".to_owned(), None, Some("{}".to_owned()));
    assert_eq!(report_presets(&c, Some(add.clone())).unwrap().len(), 1);
    assert!(report_presets(&c, Some(add)).is_err());
    assert!(report_presets(&other, None).unwrap().is_empty());
    let stale = ("A".to_owned(), Some("old".to_owned()), None);
    assert!(report_presets(&c, Some(stale)).is_err());
    let remove = ("A".to_owned(), Some("{}".to_owned()), None);
    assert!(report_presets(&c, Some(remove)).unwrap().is_empty());
}

#[test]
fn archived_report_keeps_sums_after_entries_change() {
    let (dir, c) = base();
    let (_other, other) = base();
    let (from, to) = ("2026-01-01", "2026-01-31");
    let sums = |c: &Connection| -> Vec<Vec<String>> {
        account_turnovers(c, &["01".into()], from, to, None)
            .unwrap()
            .into_iter()
            .map(|row| vec![row.entry.document, row.kopecks])
            .collect()
    };
    let before = sums(&c);
    assert_eq!(before.len(), 2);
    let params = r#"{"source":"account"}"#;
    let id = archive_save(&c, "Звіт за рахунком", params, &before).unwrap();
    assert!(archive_save(&c, "Порожній", params, &[]).is_err());
    assert!(archive_save(&c, "Не об'єкт", "[]", &before).is_err());
    assert!(report_archive(&other).unwrap().is_empty());
    // змінюємо проводку й повторно відкриваємо базу: перерахунок інший, примірник той самий
    c.execute(
        "UPDATE entry SET amount = 9999 WHERE doc = x'bb' AND line = 1",
        [],
    )
    .unwrap();
    drop(c);
    let c = oblik_storage::open(&dir.path().join("a.oblik")).unwrap();
    let after = sums(&c);
    assert_ne!(after, before);
    let copy = archive_rows(&c, id).unwrap();
    assert_eq!(copy.rows, before);
    assert_eq!(copy.params, params);
    assert!(!copy.created.is_empty());
    let list = report_archive(&c).unwrap();
    assert_eq!((list.len(), list[0].lines), (1, 2));
    // повторне збереження дає окремий примірник, а старий не змінюється
    let second = archive_save(&c, "Після змін", params, &after).unwrap();
    assert_ne!(second, id);
    assert_eq!(archive_rows(&c, id).unwrap().rows, before);
    assert_eq!(report_archive(&c).unwrap()[0].id, second);
    archive_remove(&c, id).unwrap();
    assert!(archive_rows(&c, id).is_err());
    assert!(archive_remove(&c, id).is_err());
    assert_eq!(archive_rows(&c, second).unwrap().rows, after);
}

#[test]
fn esv_people_sums_each_person_with_card_data() {
    let (_dir, c) = base();
    table(
        &c,
        400,
        "ФизическиеЛица",
        "Довідник",
        "ID Marked:bool Folder:bool Description:str ФИО:str ДатаРождения:date КодПоДРФО:str",
    );
    table(
        &c,
        913,
        "ЕСВПоСотрудникам",
        "Регістр накопичення",
        "Period:date Active:bool Организация ФизическоеЛицо БазаВзноса:num:2 Сумма:num:2 \
         БазаДоначисление:num:2 РезультатДоначисление:num:2 База:num:2",
    );
    c.execute_batch(
        "INSERT INTO t400 (c0, c3, c4, c6) VALUES
         (x'a1', 'Ів', 'Іваненко Іван', '1234567890'), (x'a2', 'Пе', 'Петренко Петро', '0987654321');
         INSERT INTO t913 VALUES
         ('2026-02-01',1,'A',x'a1',10000,2200,1000,220,12000),
         ('2026-02-28 23:59:59',1,'A',x'a1',5000,1100,NULL,NULL,5000),
         ('2026-02-03',1,'A',x'a2',100,22,0,0,100),
         ('2026-02-03',0,'A',x'a2',100,22,0,0,100),
         ('2026-03-01',1,'A',x'a1',100,22,0,0,100);",
    )
    .unwrap();
    let people = esv_people(&c, "2026-02").unwrap();
    assert_eq!(people.rows.len(), 2);
    let first = &people.rows[0];
    assert_eq!(
        (first.person.as_str(), first.tax_code.as_str()),
        ("Іваненко Іван", "1234567890")
    );
    assert_eq!(first.records, 2);
    assert_eq!(first.accrued, scaled(17000, 2));
    assert_eq!(first.base, scaled(14000, 2));
    assert_eq!(first.contribution, scaled(3080, 2));
    assert_eq!(people.rows[1].records, 1);
    assert_eq!(people.totals.records, 3);
    assert_eq!(people.totals.base, scaled(14100, 2));
    assert_eq!(people.totals.total, scaled(3322, 2));
    let book = esv_people_xlsx(&c, "2026-02").unwrap();
    assert!(book.starts_with(b"PK\x03\x04"));
    assert!(esv_people_xlsx(&c, "2026-04").is_err());
    assert!(esv_people(&c, "2026-13").is_err());
    // у реальних базах «Сумма» має 6 знаків: результат той самий
    c.execute(
        "UPDATE src_column SET scale = 6 WHERE table_id = 913 AND name = 'Сумма'",
        [],
    )
    .unwrap();
    c.execute("UPDATE t913 SET c5 = c5 * 10000", []).unwrap();
    let wide = esv_people(&c, "2026-02").unwrap();
    assert_eq!(wide.totals.total, people.totals.total);
    assert_eq!(wide.rows[0].contribution, people.rows[0].contribution);
    c.execute("UPDATE src_column SET scale=0 WHERE table_id=913", [])
        .unwrap();
    assert!(esv_people(&c, "2026-02").is_err());
}

#[test]
fn pit_people_groups_income_by_person_and_kind() {
    let (_dir, c) = base();
    table(
        &c,
        400,
        "ФизическиеЛица",
        "Довідник",
        "ID Marked:bool Folder:bool Description:str ФИО:str ДатаРождения:date КодПоДРФО:str",
    );
    table(
        &c,
        914,
        "НДФЛПоСотрудникам",
        "Регістр накопичення",
        "Period:date Active:bool Организация ФизическоеЛицо ДоходНДФЛ Налог:num:2 Доход:num:2",
    );
    c.execute_batch(
        "INSERT INTO t400 (c0, c3, c4, c6) VALUES (x'a1', 'Ів', 'Іваненко Іван', '1234567890');
         INSERT INTO t914 VALUES
         ('2026-02-01',1,'A',x'a1','Зарплата',1800,10000),
         ('2026-02-15',1,'A',x'a1','Зарплата',900,5000),
         ('2026-02-15',1,'A',x'a1','Премія',180,1000),
         ('2026-02-15',0,'A',x'a1','Зарплата',900,5000),
         ('2026-03-01',1,'A',x'a1','Зарплата',900,5000);",
    )
    .unwrap();
    let data = pit_people(&c, "2026-02").unwrap();
    assert_eq!(data.rows.len(), 2);
    let (salary, bonus) = (&data.rows[0], &data.rows[1]);
    assert_eq!(salary.income_kind, "Зарплата");
    assert_eq!(
        (salary.records, salary.person.as_str()),
        (2, "Іваненко Іван")
    );
    assert_eq!(salary.tax_code, "1234567890");
    assert_eq!(salary.income, scaled(15000, 2));
    assert_eq!(salary.tax, scaled(2700, 2));
    assert_eq!(bonus.income_kind, "Премія");
    assert_eq!(data.totals.records, 3);
    assert_eq!(data.totals.income, scaled(16000, 2));
    assert_eq!(data.totals.tax, scaled(2880, 2));
    let book = pit_people_xlsx(&c, "2026-02").unwrap();
    assert!(book.starts_with(b"PK\x03\x04"));
    assert!(pit_people_xlsx(&c, "2026-04").is_err());
    assert!(pit_people(&c, "2026-13").is_err());
    c.execute("UPDATE src_column SET scale=0 WHERE table_id=914", [])
        .unwrap();
    assert!(pit_people(&c, "2026-02").is_err());
}

#[test]
fn register_slice_gives_balance_and_latest_record() {
    let (_dir, c) = base();
    table(
        &c,
        920,
        "Остатки",
        "Регістр накопичення",
        "Period:date Active:bool RecordKind:num Склад Сума:num:2",
    );
    table(
        &c,
        921,
        "Курс",
        "Регістр відомостей",
        "Period:date Валюта Курс:num:2",
    );
    c.execute_batch(
        "INSERT INTO src_role VALUES (920,3,'dimension'), (920,4,'resource'),
             (921,1,'dimension'), (921,2,'resource');
         INSERT INTO t920 VALUES
             ('2026-01-10 00:00:00',1,0,'A',10000), ('2026-01-20 00:00:00',1,1,'A',2500),
             ('2026-01-25 00:00:00',1,0,'B',500), ('2026-01-31 23:59:59',1,1,'B',500),
             ('2026-02-01 00:00:00',1,0,'A',700), ('2026-01-15 00:00:00',0,0,'A',9999);
         INSERT INTO t921 VALUES
             ('2026-01-01 00:00:00','USD',3000), ('2026-01-20 00:00:00','USD',3100),
             ('2026-02-01 00:00:00','USD',3200), ('2026-01-05 00:00:00','EUR',3500);",
    )
    .unwrap();
    // склад B вичерпано, неактивні й пізніші записи не враховуються
    let balance = register_slice(&c, 920, "2026-01-31").unwrap();
    assert_eq!(balance.mode, "balance");
    assert_eq!(balance.rows.len(), 1);
    assert_eq!(balance.rows[0], ["A", "2", "75,00"]);
    let later = register_slice(&c, 920, "2026-02-01").unwrap();
    assert_eq!(later.rows[0][2], scaled(8200, 2));
    let last = register_slice(&c, 921, "2026-01-31").unwrap();
    assert_eq!(last.mode, "last");
    assert_eq!(last.rows.len(), 2);
    assert_eq!(last.rows[0][1], "EUR");
    assert_eq!(last.rows[1], ["20.01.2026", "USD", "31,00"]);
    assert!(register_slice(&c, 920, "не дата").is_err());
    assert!(register_slice(&c, 1, "2026-01-31").is_err());
    c.execute("DELETE FROM src_role WHERE table_id = 920", [])
        .unwrap();
    assert!(register_slice(&c, 920, "2026-01-31").is_err());
}

/// Для ручної перевірки в M.E.Doc: якщо задано `OBLIK_XML_OUT`, складені файли (вигадані дані) пишуться туди.
fn keep_xml(sub: &str, files: &[XmlFile]) {
    if let Ok(root) = std::env::var("OBLIK_XML_OUT") {
        let dir = std::path::Path::new(&root).join(sub);
        std::fs::create_dir_all(&dir).unwrap();
        for file in files {
            std::fs::write(dir.join(&file.name), &file.bytes).unwrap();
        }
    }
}

#[test]
fn esv_xml_builds_main_form_and_appendix_with_extra_line() {
    let (_dir, c) = base();
    table(
        &c,
        400,
        "ФизическиеЛица",
        "Довідник",
        "ID Marked:bool Folder:bool Description:str ФИО:str ДатаРождения:date КодПоДРФО:str",
    );
    table(
        &c,
        915,
        "ЕСВПоСотрудникам",
        "Регістр накопичення",
        "Period:date Active:bool Организация ФизическоеЛицо ВидЕСВ КатегорияЕСВ \
         СтатьяНалоговойДекларации База:num:2 БазаВзноса:num:2 БазаДоначисление:num:2 \
         РезультатДоначисление:num:2 Сумма:num:2",
    );
    c.execute_batch(
        "INSERT INTO t400 (c0, c3, c4, c6) VALUES
         (x'a1', 'Ів', 'Іваненко Іван Іванович', '1234567890'),
         (x'a2', 'Пе', 'Петренко Петро Петрович', '0987654321');
         INSERT INTO t915 VALUES
         ('2026-07-05 00:00:00',1,'A',x'a1','Основна зарплата','Найманий працівник','Нарахування ЄСВ (22 %)',
          1000000,1000000,0,0,220000),
         ('2026-07-06 00:00:00',1,'A',x'a2','Основна зарплата','Найманий працівник','Нарахування ЄСВ (22 %)',
          500000,864700,364700,80234,190234);",
    )
    .unwrap();
    let header = r#"{"tin":"32764314","name":"Тест","c_reg":26,"c_raj":10,"c_sti":2600,
        "fill_date":"2026-08-10","boss_tin":"1111111111","boss_name":"Т Т",
        "katottg":"UA26040010010012345","address":"м. Т","zip":"79000","sti_name":"ДПІ","kved":"49.39"}"#;
    let files = esv_xml(&c, "2026-07", header, false).unwrap();
    assert_eq!(files.len(), 2);
    keep_xml("esv", &files);
    assert_eq!(
        files[0].name,
        "26000032764314J0500111100000000110720262600.xml"
    );
    let main = String::from_utf8_lossy(&files[0].bytes).into_owned();
    for part in [
        "<R0101G3>15000.00</R0101G3>",
        "<R0102G3>18647.00</R0102G3>",
        "<R01025G3>3647.00</R01025G3>",
        "<R0103G3>4102.34</R0103G3>",
        "<R01035G3>802.34</R01035G3>",
        "<R091G3>2</R091G3>",
    ] {
        assert!(main.contains(part), "{part}");
    }
    let at = |text: &str, tag: &str| text.find(tag).unwrap();
    assert!(
        at(&main, "<HZ>") < at(&main, "<R0101G3>") && at(&main, "<R0107G3>") < at(&main, "<HFILL>")
    );
    let d1 = String::from_utf8_lossy(&files[1].bytes).into_owned();
    assert!(d1.contains("<T1RXXXXG9 ROWNUM=\"3\">13</T1RXXXXG9>"));
    assert!(d1.contains("<T1RXXXXG18 ROWNUM=\"3\">3647.00</T1RXXXXG18>"));
    assert!(d1.contains("<R01G20>4102.34</R01G20>"));
    assert!(d1.contains("<HBOS>"));
    // кирилиця у windows-1251: «І» — байт 0xB2
    assert!(files[1].bytes.contains(&0xB2));
    assert!(esv_xml(&c, "2026-07", "{}", false).is_err());
    assert!(esv_xml(&c, "2026-09", header, false).is_err());
    // лікарняні потребують явного дозволу
    c.execute(
        "INSERT INTO t915 VALUES ('2026-07-07 00:00:00',1,'A',x'a1','Лікарняні','Працівник на лікарняному',
         'Нарахування ЄСВ (22 %)',100000,100000,0,0,22000)",
        [],
    )
    .unwrap();
    assert!(esv_xml(&c, "2026-07", header, false).is_err());
    let allowed = header.replace("\"kved\"", "\"verified_cases\":[\"sick\"],\"kved\"");
    assert!(esv_xml(&c, "2026-07", &allowed, false).is_ok());
}

#[test]
fn esv_xml_adds_pit_appendix_with_levy_and_settlements() {
    let (_dir, c) = base();
    table(
        &c,
        400,
        "ФизическиеЛица",
        "Довідник",
        "ID Marked:bool Folder:bool Description:str ФИО:str ДатаРождения:date КодПоДРФО:str",
    );
    table(
        &c,
        401,
        "ВидыДоходовНДФЛ",
        "Довідник",
        "ID Marked:bool Code:str Description:str",
    );
    table(
        &c,
        915,
        "ЕСВПоСотрудникам",
        "Регістр накопичення",
        "Period:date Active:bool Организация ФизическоеЛицо ВидЕСВ КатегорияЕСВ \
         СтатьяНалоговойДекларации База:num:2 БазаВзноса:num:2 БазаДоначисление:num:2 \
         РезультатДоначисление:num:2 Сумма:num:2",
    );
    table(
        &c,
        916,
        "НДФЛПоСотрудникам",
        "Регістр накопичення",
        "Period:date Active:bool Организация ФизическоеЛицо ДоходНДФЛ Налог:num:2 Доход:num:2",
    );
    table(
        &c,
        917,
        "ВзаиморасчетыПоНДФЛ",
        "Регістр накопичення",
        "Period:date Active:bool RecordKind:num Организация Контрагент \
         ПериодВзаиморасчетов:date ДоходНДФЛ Налог:num:2 Доход:num:2",
    );
    c.execute_batch(
        "INSERT INTO t400 (c0, c3, c4, c6) VALUES (x'a1', 'Ів', 'Іваненко Іван Іванович', '1234567890');
         INSERT INTO t401 (c0, c2, c3) VALUES (x'b1', '101', 'Зарплата'), (x'b2', 'ВЗ', 'Військовий збір');
         INSERT INTO t915 VALUES
         ('2026-07-05 00:00:00',1,'A',x'a1','Основна зарплата','Найманий працівник','Нарахування ЄСВ (22 %)',
          1000000,1000000,0,0,220000);
         INSERT INTO t916 VALUES
         ('2026-07-05 00:00:00',1,'A',x'a1',x'b1',180000,1000000),
         ('2026-07-05 00:00:00',1,'A',x'a1',x'b2',15000,1000000);
         INSERT INTO t917 VALUES
         ('2026-07-20 00:00:00',1,1,'A',x'a1','2026-07-01 00:00:00',x'b1',180000,990000),
         ('2026-07-20 00:00:00',1,0,'A',x'a1','2026-07-01 00:00:00',x'b1',180000,1000000);",
    )
    .unwrap();
    let header = r#"{"tin":"32764314","name":"Тест","c_reg":26,"c_raj":10,"c_sti":2600,
        "fill_date":"2026-08-10","boss_tin":"1111111111","boss_name":"Т Т",
        "katottg":"UA26040010010012345","address":"м. Т","zip":"79000","sti_name":"ДПІ","kved":"49.39"}"#;
    assert_eq!(esv_xml(&c, "2026-07", header, false).unwrap().len(), 2);
    let files = esv_xml(&c, "2026-07", header, true).unwrap();
    assert_eq!(files.len(), 3);
    keep_xml("esv-pit", &files);
    let pit = String::from_utf8_lossy(&files[2].bytes).into_owned();
    for part in [
        "<T1RXXXXG02 ROWNUM=\"1\">1234567890</T1RXXXXG02>",
        "<T1RXXXXG03A ROWNUM=\"1\">10000.00</T1RXXXXG03A>",
        "<T1RXXXXG03 ROWNUM=\"1\">9900.00</T1RXXXXG03>",
        "<T1RXXXXG04A ROWNUM=\"1\">1800.00</T1RXXXXG04A>",
        "<T1RXXXXG5A ROWNUM=\"1\">150.00</T1RXXXXG5A>",
        "<T1RXXXXG05 ROWNUM=\"1\">101</T1RXXXXG05>",
        "<R01G03A>10000.00</R01G03A>",
    ] {
        assert!(pit.contains(part), "{part}");
    }
    let main = String::from_utf8_lossy(&files[0].bytes).into_owned();
    assert!(main.contains("<R064G3>1</R064G3>"));
    assert!(files[2].name.contains("J0510411"));
}

#[test]
fn reconcile_collects_settlements_of_one_party() {
    let (_dir, c) = base();
    table(&c, 420, "Контрагенты", "Довідник", "ID Description:str");
    c.execute_batch(
        "INSERT INTO t420 VALUES (x'f1','Покупець'), (x'f2','Інший');
         INSERT INTO ref VALUES (x'f2','Інший');
         INSERT INTO account VALUES (x'36','361','Покупці',NULL,'361',0),
             (x'63','631','Постачальники',NULL,'631',0);
         INSERT INTO entry (period,doc,line,dt,ct,amount,active) VALUES
             ('2025-12-20 10:00:00',x'a1',1,x'36',x'03',10000,1),
             ('2026-01-10 10:00:00',x'a2',1,x'02',x'36',4000,1),
             ('2026-01-20 10:00:00',x'a3',1,x'36',x'03',5000,1),
             ('2026-01-25 10:00:00',x'a4',1,x'02',x'63',2000,1),
             ('2026-01-26 10:00:00',x'a5',1,x'36',x'03',700,1),
             ('2026-01-27 10:00:00',x'a6',1,x'36',x'03',900,0),
             ('2026-02-05 10:00:00',x'a7',1,x'36',x'03',300,1);
         INSERT INTO entry_dim VALUES
             (x'a1',1,0,NULL,x'f1'), (x'a2',1,1,NULL,x'f1'), (x'a3',1,0,NULL,x'f1'),
             (x'a4',1,1,NULL,x'f1'), (x'a5',1,0,NULL,x'f2'), (x'a6',1,0,NULL,x'f1'),
             (x'a7',1,0,NULL,x'f1');",
    )
    .unwrap();
    let parties = reconcile_parties(&c).unwrap();
    assert_eq!(parties.len(), 2);
    let act = reconcile(&c, "f1", "2026-01-01", "2026-01-31").unwrap();
    assert_eq!(act.opening_debit, "100,00");
    assert_eq!(act.rows.len(), 3);
    assert_eq!(act.rows[0].accounts, "361");
    assert_eq!(act.rows[0].credit, "40,00");
    assert_eq!(act.turnover_debit, "50,00");
    assert_eq!(act.turnover_credit, "60,00");
    assert_eq!(act.closing_debit, "90,00");
    assert_eq!(act.closing_credit, "");
    let book = reconcile_xlsx(&c, "f1", "2026-01-01", "2026-01-31").unwrap();
    assert!(book.starts_with(b"PK\x03\x04"));
    assert!(reconcile_xlsx(&c, "f1", "2026-13", "2026-01-31").is_err());
    c.execute(
        "UPDATE ref SET text = 'Покупець <А&Б>' WHERE id = x'f1'",
        [],
    )
    .unwrap();
    let form = reconcile_form(&c, "f1", "2026-01-01", "2026-01-31").unwrap();
    assert!(form.contains("Покупець &lt;А&amp;Б&gt;"), "{form}");
    assert!(form.contains("з 01.01.2026 по 31.01.2026"), "{form}");
    assert!(form.contains("сальдо: дебет 90,00"), "{form}");
}

#[test]
fn account_balance_covers_subaccounts_once() {
    let (_dir, c) = base();
    let both = vec!["01".to_string(), "02".to_string()];
    // до 2026-01-01: 100,00 на 301; за січень: +25,50 і -0,50
    for accounts in [&both[..1], &both[..]] {
        let b = account_balance(&c, accounts, "2026-01-01", "2026-01-31").unwrap();
        assert_eq!(b.opening_debit, "100,00");
        assert_eq!(b.closing_debit, "125,00");
        assert_eq!(b.closing_credit, "");
    }
    let income = account_balance(&c, &["03".to_string()], "2026-01-01", "2026-01-31").unwrap();
    assert_eq!(income.closing_credit, "125,00");
    assert!(account_balance(&c, &both, "2026-13", "2026-01-31").is_err());
}

#[test]
fn stock_shows_quantities_and_sums_by_item_and_store() {
    let (_dir, c) = base();
    table(&c, 430, "Номенклатура", "Довідник", "ID Description:str");
    table(&c, 431, "Склады", "Довідник", "ID Description:str");
    c.execute_batch(
        "INSERT INTO t430 VALUES (x'e1','Пальне'), (x'e2','Мастило');
         INSERT INTO t431 VALUES (x'c1','Основний');
         INSERT INTO ref VALUES (x'e1','Пальне'), (x'e2','Мастило'), (x'c1','Основний');
         INSERT INTO account VALUES (x'28','281','Товари',NULL,'281',0);
         INSERT INTO entry (period,doc,line,dt,ct,amount,qty_dt,qty_ct,active) VALUES
             ('2025-12-20 10:00:00',x'a1',1,x'28',x'03',10000,5000,NULL,1),
             ('2026-01-10 10:00:00',x'a2',1,x'28',x'03',6000,2000,NULL,1),
             ('2026-01-15 10:00:00',x'a3',1,x'03',x'28',4000,NULL,1500,1),
             ('2026-01-16 10:00:00',x'a4',1,x'03',x'28',900,NULL,100,0),
             ('2026-02-01 10:00:00',x'a5',1,x'28',x'03',700,1000,NULL,1);
         INSERT INTO entry_dim VALUES
             (x'a1',1,0,NULL,x'e1'), (x'a1',1,0,NULL,x'c1'),
             (x'a2',1,0,NULL,x'e1'), (x'a2',1,0,NULL,x'c1'),
             (x'a3',1,1,NULL,x'e1'), (x'a3',1,1,NULL,x'c1'),
             (x'a5',1,0,NULL,x'e2');",
    )
    .unwrap();
    let report = stock(&c, "2026-01-01", "2026-01-31").unwrap();
    assert_eq!(report.rows.len(), 1, "{:?}", report.rows);
    let row = &report.rows[0];
    assert_eq!(
        (row.item.as_str(), row.store.as_str()),
        ("Пальне", "Основний")
    );
    assert_eq!(row.account, "281");
    assert_eq!(row.opening_quantity, "5,000");
    assert_eq!(row.in_quantity, "2,000");
    assert_eq!(row.out_quantity, "1,500");
    assert_eq!(row.closing_quantity, "5,500");
    assert_eq!(row.closing, "120,00");
    assert_eq!(report.incoming, "60,00");
    assert_eq!(report.closing, "120,00");
    let february = stock(&c, "2026-02-01", "2026-02-28").unwrap();
    assert_eq!(february.rows.len(), 2);
    assert_eq!(february.rows[0].item, "Мастило");
    let book = stock_xlsx(&c, "2026-01-01", "2026-01-31").unwrap();
    assert!(book.starts_with(b"PK\x03\x04"));
    assert!(stock(&c, "2026-13", "2026-01-31").is_err());
}

// ---- військовий облік: витяги з Реєстру (усі дані вигадані)

fn crc_zip(files: &[(&str, Vec<u8>)], deflate: bool) -> Vec<u8> {
    use std::io::Write;
    let mut out: Vec<u8> = Vec::new();
    let mut directory: Vec<u8> = Vec::new();
    for (name, body) in files {
        let offset = out.len() as u32;
        let packed = if deflate {
            let mut encoder =
                flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
            encoder.write_all(body).unwrap();
            encoder.finish().unwrap()
        } else {
            body.clone()
        };
        let method: u16 = if deflate { 8 } else { 0 };
        let mut common: Vec<u8> = Vec::new();
        for word in [20u16, 0, method, 0, 33] {
            common.extend(word.to_le_bytes());
        }
        common.extend(crc32fast::hash(body).to_le_bytes());
        common.extend((packed.len() as u32).to_le_bytes());
        common.extend((body.len() as u32).to_le_bytes());
        common.extend((name.len() as u16).to_le_bytes());
        common.extend([0; 2]);
        out.extend(b"PK\x03\x04");
        out.extend(&common);
        out.extend(name.as_bytes());
        out.extend(&packed);
        directory.extend(b"PK\x01\x02");
        directory.extend(20u16.to_le_bytes());
        directory.extend(common);
        directory.extend([0; 10]);
        directory.extend(offset.to_le_bytes());
        directory.extend(name.as_bytes());
    }
    let start = out.len() as u32;
    let length = directory.len() as u32;
    let count = files.len() as u16;
    out.extend(directory);
    out.extend(b"PK\x05\x06");
    out.extend([0; 4]);
    out.extend(count.to_le_bytes());
    out.extend(count.to_le_bytes());
    out.extend(length.to_le_bytes());
    out.extend(start.to_le_bytes());
    out.extend([0; 2]);
    out
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Книга з одним аркушем; клітинки — вбудований текст.
fn sheet_book(rows: &[Vec<&str>], deflate: bool) -> Vec<u8> {
    let mut xml = String::from("<worksheet><sheetData>");
    for (r, row) in rows.iter().enumerate() {
        xml.push_str(&format!("<row r=\"{}\">", r + 1));
        for (i, text) in row.iter().enumerate() {
            let letter = (b'A' + i as u8) as char;
            xml.push_str(&format!(
                "<c r=\"{letter}{}\" t=\"inlineStr\"><is><t>{}</t></is></c>",
                r + 1,
                escaped(text)
            ));
        }
        xml.push_str("</row>");
    }
    xml.push_str("</sheetData></worksheet>");
    crc_zip(&[("xl/worksheets/sheet1.xml", xml.into_bytes())], deflate)
}

const DETAILED_HEAD: [&str; 19] = [
    "Прізвище, ім’я, по батькові",
    "РНОКПП",
    "Дата народження",
    "Серія та номер паспорту",
    "Номер ID картки",
    "Адреса зареєстрованого місця проживання",
    "Адреса фактичного місця проживання",
    "Ідентифікатор військовозобов'язаного",
    "Вид обліку особи",
    "Статус обліку особи",
    "Належність до резервістів",
    "Бронювання",
    "Дата кінця бронювання",
    "Причина відстрочки",
    "Дата закінчення відстрочки",
    "Військове звання",
    "Військово-облікова спеціальність",
    "Найменування ТЦК, органу СБУ, відповідного підрозділу розвідки",
    "Військова служба",
];

/// Рядок детальної форми: ім’я, код, дата, звання, статус бронювання; решта порожня.
fn detailed(
    name: &'static str,
    code: &'static str,
    birth: &'static str,
    rank: &'static str,
) -> Vec<&'static str> {
    let mut row = vec![""; 19];
    row[0] = name;
    row[1] = code;
    row[2] = birth;
    row[7] = "РЕЄСТР-1";
    row[9] = "Перебуває на обліку";
    row[15] = rank;
    row
}

fn people_base() -> (tempfile::TempDir, Connection) {
    let (dir, c) = base();
    table(
        &c,
        400,
        "ФизическиеЛица",
        "Довідник",
        "ID Marked:bool Folder:bool Description:str ФИО:str ДатаРождения:date КодПоДРФО:str",
    );
    c.execute_batch(
        "INSERT INTO t400 VALUES
            (x'01', 0, 0, 'Особа Перша', 'Особа Перша Тестівна', '1990-05-17 00:00:00', '1000000001'),
            (x'02', 0, 0, 'Особа Друга', 'Особа Друга Тестівна', '1985-01-02 00:00:00', '1000000002');",
    )
    .unwrap();
    (dir, c)
}

fn rows_in(c: &Connection, table: &str) -> i64 {
    c.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
        .unwrap()
}

#[test]
fn sha256_matches_the_known_digests() {
    use crate::military::sha256;
    assert_eq!(
        sha256(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(sha256(&[b'x'; 200]).len(), 64);
}

#[test]
fn xlsx_reader_handles_stored_deflated_shared_strings_and_numbers() {
    use crate::military::read_xlsx;
    let rows = vec![vec!["Рядок & <один>", "2"], vec!["", "три"]];
    let plain = read_xlsx(&sheet_book(&rows, false)).unwrap();
    let packed = read_xlsx(&sheet_book(&rows, true)).unwrap();
    assert_eq!(plain, packed);
    assert_eq!(
        plain[0],
        vec!["Рядок & <один>".to_string(), "2".to_string()]
    );
    assert_eq!(plain[1], vec![String::new(), "три".to_string()]);
    let shared =
        "<sst><si><t>Спільний</t></si><si><r><t>Скл</t></r><r><t>адений</t></r></si></sst>";
    let sheet = "<worksheet><sheetData><row r=\"1\"><c r=\"A1\" t=\"s\"><v>0</v></c><c r=\"C1\" t=\"s\"><v>1</v></c><c r=\"D1\"><v>45292</v></c></row></sheetData></worksheet>";
    let book = crc_zip(
        &[
            ("xl/sharedStrings.xml", shared.as_bytes().to_vec()),
            ("xl/worksheets/sheet1.xml", sheet.as_bytes().to_vec()),
        ],
        true,
    );
    let read = read_xlsx(&book).unwrap();
    assert_eq!(read[0], vec!["Спільний", "", "Складений", "45292"]);
    assert!(read_xlsx("це не архів".as_bytes()).is_err());
    assert!(read_xlsx(&[]).is_err());
}

#[test]
fn military_import_previews_without_writing_and_applies_once() {
    let (_dir, c) = people_base();
    let head: Vec<&str> = DETAILED_HEAD.to_vec();
    let rows = vec![
        head.clone(),
        detailed(
            "Особа Перша Тестівна",
            "1000000001",
            "17.05.1990",
            "Лейтенант",
        ),
        detailed(
            "Невідома Особа Тестівна",
            "1000000099",
            "01.01.1980",
            "Майор",
        ),
        detailed(
            "Особа Друга Тестівна",
            "1000000002",
            "03.03.1999",
            "Капітан",
        ),
    ];
    let book = sheet_book(&rows, true);

    let preview = military_preview(&c, &book).unwrap();
    assert_eq!(preview.form, "detailed");
    assert_eq!(
        (preview.rows.len(), preview.matched, preview.skipped),
        (3, 1, 2)
    );
    assert_eq!(preview.rows[0].state, "match");
    assert_eq!(preview.rows[1].state, "nobody");
    assert_eq!(preview.rows[2].state, "conflict");
    assert!(preview.rows[0]
        .changes
        .iter()
        .any(|ch| ch.field == "military_rank" && ch.state == "add"));
    assert_eq!(rows_in(&c, "military_profile"), 0);
    assert_eq!(rows_in(&c, "military_import"), 0);

    assert!(military_import(&c, "витяг.xlsx", &book, "interesting").is_err());
    let first = military_import(&c, "витяг.xlsx", &book, "fill").unwrap();
    assert_eq!((first.total, first.matched, first.updated), (3, 1, 1));
    assert_eq!(first.skipped.len(), 2);
    assert_eq!(rows_in(&c, "t400"), 2);
    let profiles = military_profiles(&c).unwrap();
    assert_eq!(profiles.len(), 1);
    assert_eq!(profiles[0].name, "Особа Перша Тестівна");
    let rank = |c: &Connection| {
        military_profiles(c).unwrap()[0]
            .fields
            .iter()
            .find(|f| f.field == "military_rank")
            .map(|f| f.new.clone())
            .unwrap_or_default()
    };
    assert_eq!(rank(&c), "Лейтенант");

    let again = military_import(&c, "витяг.xlsx", &book, "fill").unwrap();
    assert_eq!((again.matched, again.updated), (1, 0));
    assert_eq!(rows_in(&c, "military_history"), 1);
    assert_eq!(rows_in(&c, "military_import"), 2);
    let imports = military_imports(&c).unwrap();
    assert_eq!(imports.len(), 2);
    assert_eq!(imports[0].sha256, preview.sha256);

    // новий файл: «доповнити» не чіпає наявне, «оновити» міняє, порожнє нічого не стирає
    let newer = sheet_book(
        &[
            head.clone(),
            detailed(
                "Особа Перша Тестівна",
                "1000000001",
                "17.05.1990",
                "Старший лейтенант",
            ),
        ],
        false,
    );
    let source = |c: &Connection| military_profiles(c).unwrap()[0].source.clone();
    military_import(&c, "новий.xlsx", &newer, "fill").unwrap();
    assert_eq!(rank(&c), "Лейтенант");
    // значення з нового файла не взято, тож джерелом лишається попередній
    assert!(source(&c).ends_with(":витяг.xlsx"));
    military_import(&c, "новий.xlsx", &newer, "update").unwrap();
    assert_eq!(rank(&c), "Старший лейтенант");
    assert!(source(&c).ends_with(":новий.xlsx"));
    // ті самі значення в іншому файлі підтверджують профіль і в режимі «доповнити»
    military_import(&c, "той-самий.xlsx", &newer, "fill").unwrap();
    assert!(source(&c).ends_with(":той-самий.xlsx"));
    assert_eq!(rows_in(&c, "military_history"), 2);
    let blank = sheet_book(
        &[
            head,
            detailed("Особа Перша Тестівна", "1000000001", "17.05.1990", ""),
        ],
        false,
    );
    military_import(&c, "порожній.xlsx", &blank, "update").unwrap();
    assert_eq!(rank(&c), "Старший лейтенант");
}

#[test]
fn military_import_matches_by_name_and_birth_and_refuses_unknown_books() {
    let (_dir, c) = people_base();
    let head: Vec<&str> = DETAILED_HEAD.to_vec();
    // без РНОКПП: зіставлення за ім’ям і датою народження
    let book = sheet_book(
        &[
            head,
            detailed("особа  друга тестівна", "", "02.01.1985", "Сержант"),
        ],
        false,
    );
    let done = military_import(&c, "без-коду.xlsx", &book, "fill").unwrap();
    assert_eq!((done.matched, done.updated), (1, 1));
    let other = sheet_book(&[vec!["Колонка", "Інша"], vec!["а", "б"]], false);
    assert!(military_preview(&c, &other).is_err());
    assert_eq!(rows_in(&c, "military_profile"), 1);
}

#[test]
fn military_dates_come_from_text_and_excel_serials() {
    use crate::military::iso_date;
    assert_eq!(iso_date("05.03.2026"), "2026-03-05");
    assert_eq!(iso_date("2026-03-05"), "2026-03-05");
    assert_eq!(iso_date("45292"), "2024-01-01");
    assert_eq!(iso_date(""), "");
    assert_eq!(iso_date("не дата"), "");
}

#[test]
fn military_data_moves_into_a_freshly_loaded_base() {
    let (old_dir, old) = people_base();
    let book = sheet_book(
        &[
            DETAILED_HEAD.to_vec(),
            detailed("Особа Перша Тестівна", "1000000001", "17.05.1990", "солдат"),
        ],
        false,
    );
    military_import(&old, "витяг.xlsx", &book, "fill").unwrap();
    drop(old);
    let (new_dir, new) = people_base();
    drop(new);
    let old_path = old_dir.path().join("a.oblik");
    let new_path = new_dir.path().join("a.oblik");
    let report = transfer(&old_path, &new_path).unwrap();
    assert!(report.skipped.is_empty(), "{:?}", report.skipped);
    let new = oblik_storage::open(&new_path).unwrap();
    assert_eq!(military_profiles(&new).unwrap().len(), 1);
    assert_eq!(military_imports(&new).unwrap().len(), 1);
    assert_eq!(rows_in(&new, "military_history"), 1);
    drop(new);
    // у базу з уже перенесеним вдруге не пишеться
    std::fs::remove_file(&report.backup).unwrap();
    assert!(transfer(&old_path, &new_path).is_err());
}
