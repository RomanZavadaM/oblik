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
fn document_card_collects_everything() {
    let (_dir, c) = base();
    with_document(&c);
    let d = document(&c, "bb").unwrap();
    assert_eq!(d.title, "Документ №1");
    assert_eq!(d.fields[0], ("Дата".into(), "15.01.2026".into()));
    assert_eq!(d.parts[0].title, "Товари");
    assert_eq!(d.parts[0].rows, [["1", "2,00"], ["2", "3,00"]]);
    assert_eq!(d.movements[0].rows, [["15.01.2026", "5,00"]]);
    assert_eq!(d.entries.len(), 2);
    assert!(document(&c, "f1").is_err());
}

#[test]
fn any_register_can_be_grouped() {
    let (_dir, c) = base();
    with_document(&c);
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
}
