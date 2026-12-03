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
    let card = account_card(&c, "01", "2026-01-01", "2026-01-31", 0).unwrap();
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
    let page = table_rows(&c, 7, "ЦУК", 0).unwrap();
    assert_eq!(page.total, 1);
    assert_eq!(page.rows[0], ["Цукор", "1\u{a0}234,56"]);
    assert_eq!(table_rows(&c, 7, "", 0).unwrap().total, 2);
    assert!(table_rows(&c, 8, "", 0).is_err());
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
