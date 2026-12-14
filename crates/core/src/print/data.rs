//! Які дані отримує кожна форма. Назви полів — ті самі, що в бланках.
use super::generic;
use super::record::{self, object, on_date, part, title, Record};
use super::template::Data;
use super::words;
use crate::{card::entry_row, card::ENTRY_COLUMNS, scaled};
use oblik_storage::rusqlite::{Connection, OptionalExtension};
use oblik_storage::{Error, Result};

fn money(kopecks: i64) -> String {
    scaled(kopecks, 2)
}

fn blank_zero(thousandths: i64) -> String {
    if thousandths == 0 {
        String::new()
    } else {
        quantity(thousandths)
    }
}

/// Кількість без зайвих нулів після коми.
fn quantity(thousandths: i64) -> String {
    let text = scaled(thousandths, 3);
    text.trim_end_matches('0').trim_end_matches(',').to_string()
}

fn code(c: &Connection, id: Option<Vec<u8>>) -> Result<String> {
    id.map_or(Ok(String::new()), |id| title(c, &id))
}

/// Вигляд операції документа так, як його названо в переліку.
fn operation(c: &Connection, doc: &Record) -> Result<String> {
    doc.shown(c, "ВидОперации")
}

pub fn applies(c: &Connection, form: &str, name: &str, id: &[u8]) -> Result<bool> {
    let has = |p: &str| -> Result<bool> { Ok(!part(c, &format!("{name}.{p}"), id)?.is_empty()) };
    Ok(match form {
        "act" => has("Услуги")?,
        // відомість лише з податками не має кому виплачувати
        "payroll" => has("Зарплата")?,
        "waybill" | "ttn" if name == "РеализацияТоваровУслуг" => {
            has("Товары")?
        }
        "payslip" => has("Начисления")?,
        "pdfo" => has("НДФЛ")?,
        "timesheet" => has("Начисления")?,
        "registry" => has("РаботникиОрганизации")?,
        "registry_tax" => has("НДФЛ")? || has("Взносы")? || has("ВзносыФОТ")?,
        "offset" => {
            let doc = object(c, Some(id.to_vec()))?;
            operation(c, &doc)?.to_lowercase().contains("взаємозал")
        }
        _ => true,
    })
}

/// Назва, код, адреса та банківський рахунок організації чи контрагента.
struct Party {
    name: String,
    code: String,
    address: String,
    account: String,
    bank: String,
    bank_code: String,
}

fn bank(c: &Connection, account: Option<Vec<u8>>) -> Result<(String, String, String)> {
    let account = object(c, account)?;
    let bank = object(c, account.reference("Банк"))?;
    Ok((
        account.text("НомерСчета"),
        bank.text("Description"),
        bank.text("Code"),
    ))
}

/// Юридична адреса, а коли її немає — будь-яка.
fn address(c: &Connection, table: &str, id: &[u8]) -> Result<String> {
    let mut any = String::new();
    for row in part(c, &format!("{table}.КонтактнаяИнформация"), id)? {
        let kind = row.shown(c, "Вид")?;
        if !kind.contains("дрес") {
            continue;
        }
        let text = row.text("Представление");
        if kind.contains("Юридична") && !text.is_empty() {
            return Ok(text);
        }
        if any.is_empty() {
            any = text;
        }
    }
    Ok(any)
}

fn party(c: &Connection, id: Option<Vec<u8>>, account: Option<Vec<u8>>) -> Result<Party> {
    let found = object(c, id.clone())?;
    let table = match &id {
        Some(id) => record::kind_of(c, id)?.map(|(_, name)| name),
        None => None,
    };
    let full = found.text("НаименованиеПолное");
    let (account, bank, bank_code) = bank(
        c,
        account.or_else(|| found.reference("ОсновнойБанковскийСчет")),
    )?;
    Ok(Party {
        name: if full.is_empty() {
            found.text("Description")
        } else {
            full
        },
        code: found.text("КодПоЕДРПОУ"),
        address: match (&id, &table) {
            (Some(id), Some(table)) => address(c, table, id)?,
            _ => String::new(),
        },
        account,
        bank,
        bank_code,
    })
}

/// Власна організація документа з реквізитами на його дату.
fn own_party(c: &Connection, doc: &Record, account: Option<Vec<u8>>) -> Result<Party> {
    let id = doc.reference("Организация");
    let mut out = party(c, id.clone(), account)?;
    if let Some(id) = id {
        out.dated(c, &id, &doc.text("Date_Time"))?;
    }
    Ok(out)
}

impl Party {
    /// Реквізити власної організації, чинні на дату документа (облікова політика).
    fn dated(&mut self, c: &Connection, id: &[u8], date: &str) -> Result<()> {
        let series = crate::policy::series_of(id);
        let name_full = crate::policy::own_value(c, "org", &series, "name_full", date)?;
        let name = crate::policy::own_value(c, "org", &series, "name", date)?;
        for (target, value) in [
            (
                &mut self.name,
                if name_full.is_empty() {
                    name
                } else {
                    name_full
                },
            ),
            (
                &mut self.code,
                crate::policy::own_value(c, "org", &series, "code", date)?,
            ),
            (
                &mut self.address,
                crate::policy::own_value(c, "org", &series, "address", date)?,
            ),
        ] {
            if !value.is_empty() {
                *target = value;
            }
        }
        Ok(())
    }

    fn put(&self, d: &mut Data, prefix: &str) {
        for (field, value) in [
            ("name", &self.name),
            ("code", &self.code),
            ("address", &self.address),
            ("account", &self.account),
            ("bank", &self.bank),
            ("bank_code", &self.bank_code),
        ] {
            d.set(&format!("{prefix}_{field}"), value.clone());
        }
    }
}

/// `Прізвище І. П.` на дату; без запису ПІБ — назва фізичної особи.
fn person(c: &Connection, id: Option<Vec<u8>>, date: &str) -> Result<String> {
    let Some(id) = id else {
        return Ok(String::new());
    };
    // посилання на співробітника веде до фізичної особи
    let id = object(c, Some(id.clone()))?
        .reference("ФизическоеЛицо")
        .unwrap_or(id);
    let names = on_date(c, "ФИОФизическихЛиц", "ФизическоеЛицо", &id, date)?;
    let Some(name) = names.first().filter(|n| !n.text("Фамилия").is_empty()) else {
        return title(c, &id);
    };
    let mut out = name.text("Фамилия");
    for part in ["Имя", "Отчество"] {
        if let Some(first) = name.text(part).chars().next() {
            out.push_str(&format!(" {first}."));
        }
    }
    Ok(out)
}

/// Керівник, головний бухгалтер і касир, чинні на дату документа.
fn officials(c: &Connection, d: &mut Data, organization: &[u8], date: &str) -> Result<()> {
    let rows = on_date(
        c,
        "ОтветственныеЛицаОрганизаций",
        "СтруктурнаяЕдиница",
        organization,
        date,
    )?;
    for (field, role) in [
        ("director", "Керівник"),
        ("accountant", "Головний бухгалтер"),
        ("cashier", "Касир"),
    ] {
        for row in &rows {
            if row.shown(c, "ОтветственноеЛицо")? == role {
                d.set(field, person(c, row.reference("ФизическоеЛицо"), date)?);
                d.set(&format!("{field}_post"), row.shown(c, "Должность")?);
                break;
            }
        }
    }
    Ok(())
}

/// Реквізити організації та відповідальні особи на дату для кадрового наказу.
pub(super) fn order_header(c: &Connection, d: &mut Data, date: &str) -> Result<()> {
    let organization = match crate::orders::organization(c)? {
        Some(id) => Some(id),
        None => only_organization(c)?,
    };
    let mut org = party(c, organization.clone(), None)?;
    if let Some(organization) = &organization {
        org.dated(c, organization, date)?;
    }
    org.put(d, "org");
    if let Some(organization) = organization {
        officials(c, d, &organization, date)?;
    }
    Ok(())
}

/// Для об'єктів без організації: якщо в базі вона одна.
fn only_organization(c: &Connection) -> Result<Option<Vec<u8>>> {
    let table: Option<i64> = c
        .query_row(
            "SELECT id FROM src_table WHERE name = 'Организации'",
            [],
            |r| r.get(0),
        )
        .optional()?;
    let Some(table) = table else {
        return Ok(None);
    };
    let found: Vec<Vec<u8>> = c
        .prepare(&format!(
            "SELECT id FROM object WHERE table_id = {table} LIMIT 2"
        ))?
        .query_map([], |r| r.get(0))?
        .collect::<std::result::Result<_, _>>()?;
    Ok((found.len() == 1).then(|| found[0].clone()))
}

/// Номер, дата, організація та відповідальні особи.
fn header(c: &Connection, doc: &Record) -> Result<Data> {
    let mut d = Data::default();
    let mut date = doc.text("Date_Time");
    let mut number = doc.text("Number");
    // картка довідника: номер — її код, дата — сьогодні
    if date.is_empty() {
        date = c.query_row("SELECT date('now', 'localtime')", [], |r| r.get(0))?;
        number = doc.text("Code");
    }
    d.set("number", number)
        .set("date", words::date(&date))
        .set("day", crate::date_ua(date.get(..10).unwrap_or_default()))
        .flag("deleted", doc.flag("Marked"));
    let organization = match doc.reference("Организация") {
        Some(id) => Some(id),
        None => only_organization(c)?,
    };
    let mut org = party(c, organization.clone(), None)?;
    if let Some(organization) = &organization {
        org.dated(c, organization, &date)?;
    }
    org.put(&mut d, "org");
    if let Some(organization) = organization {
        officials(c, &mut d, &organization, &date)?;
    }
    let currency = doc.shown(c, "ВалютаДокумента")?;
    d.set(
        "currency",
        if currency.is_empty() {
            "грн".to_string()
        } else {
            currency
        },
    );
    Ok(d)
}

/// Сума цифрами й словами (словами — лише для гривні).
fn amount(d: &mut Data, doc: &Record, field: &str, kopecks: i64, c: &Connection) -> Result<()> {
    let currency = doc.shown(c, "ВалютаДокумента")?;
    let hryvnia = currency.is_empty() || currency == "грн" || currency == "UAH";
    d.set(field, money(kopecks)).set(
        &format!("{field}_words"),
        if hryvnia {
            words::hryvnias(kopecks)
        } else {
            format!("{} {currency}", money(kopecks))
        },
    );
    Ok(())
}

/// Кореспондуючі рахунки касового ордера з його проводок.
fn cash_accounts(
    c: &Connection,
    id: &[u8],
    incoming: bool,
    total: i64,
    doc: &Record,
    data: &mut Data,
) -> Result<Vec<Data>> {
    let currency = doc.shown(c, "ВалютаДокумента")?;
    let unit = cash_unit(&currency, doc.reference("ВалютаДокумента"))?;
    let mut found = cash_split(c, id, incoming, unit.as_deref())?;
    let mismatch = split_mismatch(&found, total, doc.flag("Posted"));
    data.flag("cash_mismatch", mismatch);
    if found.is_empty() {
        let account = code(c, doc.reference("СчетУчетаРасчетовСКонтрагентом"))?;
        found.push((account, total));
    }
    Ok(found
        .into_iter()
        .enumerate()
        .map(|(i, (account, sum))| {
            let mut row = Data::default();
            row.set("n", (i + 1).to_string())
                .set("account", account)
                .set("sum", money(sum));
            row
        })
        .collect())
}

fn vat(rows: &[Record]) -> i64 {
    rows.iter().map(|r| r.money("СуммаНДС")).sum()
}

/// Рядки товарів і послуг: №, код, назва, кількість, одиниця, ціна, сума.
fn goods(c: &Connection, rows: &[Record]) -> Result<(Vec<Data>, i64)> {
    let mut out = Vec::new();
    let mut total = 0;
    for (i, r) in rows.iter().enumerate() {
        let item = object(c, r.reference("Номенклатура"))?;
        let mut name = r.text("Содержание");
        if name.is_empty() {
            name = item.text("НаименованиеПолное");
        }
        if name.is_empty() {
            name = item.text("Description");
        }
        let mut unit = r.shown(c, "ЕдиницаИзмерения")?;
        if unit.is_empty() {
            unit = item.shown(c, "БазоваяЕдиницаИзмерения")?;
        }
        let article = item.text("Артикул");
        let sum = r.money("Сумма");
        total += sum;
        let mut row = Data::default();
        row.set("n", (i + 1).to_string())
            .set(
                "code",
                if article.is_empty() {
                    item.text("Code")
                } else {
                    article
                },
            )
            .set("name", name)
            .set("unit", unit)
            .set("quantity", quantity(r.number("Количество", 3)))
            .set("price", money(r.money("Цена")))
            .set("sum", money(sum));
        out.push(row);
    }
    Ok((out, total))
}

/// Рядки, підсумки та сума словами для рахунку, акта й накладної.
fn priced(c: &Connection, d: &mut Data, doc: &Record, rows: &[Record]) -> Result<()> {
    let (list, sum) = goods(c, rows)?;
    let tax = vat(rows);
    let included = doc.flag("СуммаВключаетНДС");
    let total = if included { sum } else { sum + tax };
    d.set("count", list.len().to_string())
        .list("rows", list)
        .set("sum", money(sum))
        .set("vat", if tax == 0 { String::new() } else { money(tax) })
        .flag("vat_included", included);
    amount(d, doc, "total", total, c)
}

fn rows_of(c: &Connection, name: &str, parts: &[&str], id: &[u8]) -> Result<Vec<Record>> {
    let mut out = Vec::new();
    for p in parts {
        out.append(&mut part(c, &format!("{name}.{p}"), id)?);
    }
    Ok(out)
}

fn waybill(c: &Connection, d: &mut Data, name: &str, id: &[u8], doc: &Record) -> Result<()> {
    let counterparty = party(c, doc.reference("Контрагент"), None)?;
    let (subject, parts, priced_rows): (&str, &[&str], bool) = match name {
        "РеализацияТоваровУслуг" => ("Видаткова накладна", &["Товары"], true),
        "ПоступлениеТоваровУслуг" => (
            "Прибуткова накладна",
            &["Товары", "Услуги", "Оборудование", "БланкиСтрогогоУчета"],
            true,
        ),
        "ПеремещениеТоваров" => ("Накладна на переміщення", &["Товары"], false),
        "ОприходованиеТоваров" => (
            "Накладна на оприбуткування",
            &["Товары", "БланкиСтрогогоУчета"],
            true,
        ),
        "ВозвратТоваровПоставщику" => {
            ("Накладна на повернення постачальнику", &["Товары"], true)
        }
        _ => (
            "Накладна на списання",
            &["Товары", "БланкиСтрогогоУчета"],
            false,
        ),
    };
    let org = own_party(c, doc, doc.reference("БанковскийСчетОрганизации"))?;
    let (from, to) = match name {
        "РеализацияТоваровУслуг" => {
            (org.name.clone(), counterparty.name.clone())
        }
        "ПоступлениеТоваровУслуг" => {
            (counterparty.name.clone(), org.name.clone())
        }
        "ОприходованиеТоваров" => (String::new(), doc.shown(c, "Склад")?),
        "ВозвратТоваровПоставщику" => {
            (org.name.clone(), counterparty.name.clone())
        }
        "ПеремещениеТоваров" => (
            doc.shown(c, "СкладОтправитель")?,
            doc.shown(c, "СкладПолучатель")?,
        ),
        _ => (doc.shown(c, "Склад")?, String::new()),
    };
    let warehouse = doc.shown(c, "Склад")?;
    let mut basis = doc.text("Основание");
    if basis.is_empty() {
        basis = doc.shown(c, "ДоговорКонтрагента")?;
    }
    let mut account = code(c, doc.reference("СчетДт"))?;
    for field in ["СубконтоДт1", "СубконтоДт2", "СубконтоДт3"] {
        let value = doc.shown(c, field)?;
        if !value.is_empty() {
            account.push_str(&format!("; {value}"));
        }
    }
    d.set("subject", subject)
        .set("from", from)
        .set("to", to)
        .set("warehouse", warehouse)
        .set("basis", basis)
        .set("account", account)
        .set("incoming_number", doc.text("НомерВходящегоДокумента"))
        .flag("transfer", name == "ПеремещениеТоваров")
        .flag("writeoff", name == "СписаниеТоваров")
        .flag("with_prices", priced_rows);
    let date = doc.text("Date_Time");
    let mut commission = Vec::new();
    for field in [
        "ПредседательКомиссии",
        "ПервыйЧленКомиссии",
        "ВторойЧленКомиссии",
        "ТретийЧленКомиссии",
    ] {
        if doc.reference(field).is_some() {
            let mut row = Data::default();
            row.set("member", person(c, doc.reference(field), &date)?);
            commission.push(row);
        }
    }
    d.list("commission", commission);
    let rows = rows_of(c, name, parts, id)?;
    priced(c, d, doc, &rows)
}

fn reconciliation(c: &Connection, d: &mut Data, name: &str, id: &[u8], doc: &Record) -> Result<()> {
    let ours = part(c, &format!("{name}.ПоДаннымОрганизации"), id)?;
    let theirs = part(c, &format!("{name}.ПоДаннымКонтрагента"), id)?;
    let side = |row: &mut Data, prefix: &str, r: Option<&Record>| {
        if let Some(r) = r {
            let (debit, credit) = (r.money("Дебет"), r.money("Кредит"));
            row.set(
                &format!("{prefix}_date"),
                crate::date_ua(r.text("Дата").get(..10).unwrap_or_default()),
            )
            .set(&format!("{prefix}_text"), r.text("Представление"))
            .set(&format!("{prefix}_debit"), crate::money(debit))
            .set(&format!("{prefix}_credit"), crate::money(credit));
        }
    };
    let rows = (0..ours.len().max(theirs.len()))
        .map(|i| {
            let mut row = Data::default();
            side(&mut row, "our", ours.get(i));
            side(&mut row, "their", theirs.get(i));
            row
        })
        .collect();
    let debit: i64 = ours.iter().map(|r| r.money("Дебет")).sum();
    let credit: i64 = ours.iter().map(|r| r.money("Кредит")).sum();
    let opening = doc.money("ОстатокНаНачало");
    let closing = opening + debit - credit;
    let org = own_party(c, doc, None)?.name;
    let other = party(c, doc.reference("Контрагент"), None)?;
    other.put(d, "partner");
    d.list("rows", rows)
        .set(
            "from",
            crate::date_ua(doc.text("ДатаНачала").get(..10).unwrap_or_default()),
        )
        .set(
            "to",
            crate::date_ua(doc.text("ДатаОкончания").get(..10).unwrap_or_default()),
        )
        .set("contract", doc.shown(c, "ДоговорКонтрагента")?)
        .set("opening_debit", crate::money(opening.max(0)))
        .set("opening_credit", crate::money((-opening).max(0)))
        .set("turnover_debit", money(debit))
        .set("turnover_credit", money(credit))
        .set("closing_debit", crate::money(closing.max(0)))
        .set("closing_credit", crate::money((-closing).max(0)))
        .set(
            "in_favour",
            match closing.signum() {
                1 => org,
                -1 => other.name.clone(),
                _ => String::new(),
            },
        )
        .set(
            "our_person",
            person(
                c,
                doc.reference("ПредставительОрганизации"),
                &doc.text("Date_Time"),
            )?,
        )
        .set("their_person", doc.shown(c, "ПредставительКонтрагента")?);
    amount(d, doc, "closing", closing.abs(), c)
}

/// Розрахункові листки: нараховане й утримане за документом по кожній особі.
fn payslip(c: &Connection, d: &mut Data, name: &str, id: &[u8], doc: &Record) -> Result<()> {
    #[derive(Default)]
    struct Slip {
        accruals: Vec<Data>,
        deductions: Vec<Data>,
        accrued: i64,
        withheld: i64,
        position: String,
    }
    let date = doc.text("Date_Time");
    let mut slips: Vec<(Vec<u8>, Slip)> = Vec::new();
    // особа рядка: сама фізична особа або та, на яку вказує співробітник
    let mut slip = |r: &Record, add: &mut dyn FnMut(&mut Slip) -> Result<()>| -> Result<()> {
        let who = match r.reference("ФизическоеЛицо") {
            Some(id) => Some(id),
            None => {
                let employee = r.reference("Сотрудник");
                object(c, employee.clone())?
                    .reference("ФизическоеЛицо")
                    .or(employee)
            }
        };
        let Some(who) = who else {
            return Ok(());
        };
        let at = match slips.iter().position(|(id, _)| *id == who) {
            Some(at) => at,
            None => {
                slips.push((who, Slip::default()));
                slips.len() - 1
            }
        };
        add(&mut slips[at].1)
    };
    let line = |title: String, sum: i64, days: i64, hours: i64| {
        let mut row = Data::default();
        row.set("title", title)
            .set("sum", money(sum))
            .set("days", blank_zero(days))
            .set("hours", blank_zero(hours));
        row
    };
    for r in part(c, &format!("{name}.Начисления"), id)? {
        let sum = r.money("Результат");
        let title = r.shown(c, "Начисление")?;
        let position = r.shown(c, "Должность")?;
        slip(&r, &mut |s| {
            s.accrued += sum;
            s.accruals.push(line(
                title.clone(),
                sum,
                r.number("ОтработаноДней", 3),
                r.number("ОтработаноЧасов", 3),
            ));
            if !position.is_empty() {
                s.position.clone_from(&position);
            }
            Ok(())
        })?;
    }
    for (part_name, field, title_field, fixed) in [
        ("НДФЛ", "Налог", "", "Податок на доходи фізичних осіб"),
        ("Взносы", "Результат", "Налог", ""),
        ("Удержания", "Результат", "Удержание", ""),
    ] {
        for r in part(c, &format!("{name}.{part_name}"), id)? {
            let sum = r.money(field);
            if sum == 0 {
                continue;
            }
            // військовий збір лежить серед ПДФО й відрізняється лише видом ставки
            let levy = r.shown(c, "ВидСтавки")?;
            let title = if levy.starts_with("Військовий") {
                levy
            } else if fixed.is_empty() {
                r.shown(c, title_field)?
            } else {
                fixed.to_string()
            };
            slip(&r, &mut |s| {
                s.withheld += sum;
                s.deductions.push(line(title.clone(), sum, 0, 0));
                Ok(())
            })?;
        }
    }
    let mut people = Vec::new();
    for (who, s) in slips {
        let found = object(c, Some(who.clone()))?;
        let mut row = Data::default();
        row.set("person", person(c, Some(who), &date)?)
            .set("tax_code", found.text("КодПоДРФО"))
            .set("position", s.position)
            .list("accruals", s.accruals)
            .list("deductions", s.deductions)
            .set("accrued", money(s.accrued))
            .set("withheld", money(s.withheld))
            .set("due", money(s.accrued - s.withheld));
        people.push(row);
    }
    d.list("people", people)
        .set("month", words::month(&doc.text("МесяцНачисления")));
    Ok(())
}

/// Авансовий звіт: видані аванси, витрачене та різниця між ними.
fn advance(c: &Connection, d: &mut Data, name: &str, id: &[u8], doc: &Record) -> Result<()> {
    let mut issued = 0;
    for r in part(c, &format!("{name}.ВыданныеАвансы"), id)? {
        issued += object(c, r.reference("ДокументАванса"))?.money("СуммаДокумента");
    }
    let spent = doc.money("СуммаДокумента");
    d.set("issued", money(issued))
        .set("spent", money(spent))
        .set("rest", crate::money((issued - spent).max(0)))
        .set("over", crate::money((spent - issued).max(0)))
        .set("spent_words", words::hryvnias(spent))
        .set(
            "person",
            person(c, doc.reference("ФизЛицо"), &doc.text("Date_Time"))?,
        );
    Ok(())
}

/// Інвентаризація: надлишок і нестача по кожному рядку.
fn differences(c: &Connection, d: &mut Data, name: &str, id: &[u8]) -> Result<()> {
    let goods = name == "ИнвентаризацияТоваровНаСкладе";
    let part_name = if goods { "Товары" } else { "ОС" };
    let mut rows = Vec::new();
    for (i, r) in part(c, &format!("{name}.{part_name}"), id)?
        .iter()
        .enumerate()
    {
        let item = r.reference(if goods {
            "Номенклатура"
        } else {
            "ОсновноеСредство"
        });
        let found = object(c, item.clone())?;
        let (fact, book, fact_sum, book_sum) = if goods {
            (
                r.number("Количество", 3),
                r.number("КоличествоУчет", 3),
                r.money("Сумма"),
                r.money("СуммаУчет"),
            )
        } else {
            let one = |field: &str| if r.flag(field) { 1000 } else { 0 };
            (
                one("НаличиеФактическое"),
                one("НаличиеПоДаннымУчета"),
                r.money("СтоимостьФактическая"),
                r.money("СтоимостьПоДаннымУчета"),
            )
        };
        let mut row = Data::default();
        row.set("n", (i + 1).to_string())
            .set("code", found.text("Code"))
            .set("name", code(c, item)?)
            .set("unit", found.shown(c, "БазоваяЕдиницаИзмерения")?)
            .set("price", money(r.money("Цена")))
            .set("fact", quantity(fact))
            .set("fact_sum", money(fact_sum))
            .set("book", quantity(book))
            .set("book_sum", money(book_sum))
            .set("more", blank_zero((fact - book).max(0)))
            .set("more_sum", crate::money((fact_sum - book_sum).max(0)))
            .set("less", blank_zero((book - fact).max(0)))
            .set("less_sum", crate::money((book_sum - fact_sum).max(0)));
        rows.push(row);
    }
    d.list("rows", rows);
    Ok(())
}

pub fn collect(c: &Connection, form: &str, name: &str, id: &[u8], doc: &Record) -> Result<Data> {
    let mut d = header(c, doc)?;
    // довідки, акти звірки та ручні операції не проводяться
    let posted = !matches!(
        name,
        "ОперацияБух" | "СправкаОДоходах" | "АктСверкиВзаиморасчетов"
    ) && doc.fields().any(|f| f.0 == "Posted");
    d.flag("draft", posted && !doc.flag("Posted"));
    generic::add(c, &mut d, name, id, doc)?;
    let date = doc.text("Date_Time");
    // варіанти довідок і накладних отримують ті самі дані, що й основна форма
    let kind = match form {
        "m11" | "m4" | "ttn" => "waybill",
        "bill_in" => "bill",
        f if f.starts_with("income") => "income",
        f => f,
    };
    match kind {
        "payslip" => payslip(c, &mut d, name, id, doc)?,
        "registry" => {
            d.set("month", words::month(&doc.text("ПериодРегистрации")));
        }
        "pdfo" | "timesheet" => {
            d.set("month", words::month(&doc.text("МесяцНачисления")));
        }
        "advance" => advance(c, &mut d, name, id, doc)?,
        "inventory" | "inventory_diff" | "os_inventory" | "os_diff" => {
            differences(c, &mut d, name, id)?
        }
        "taxinvoice" => {
            own_party(c, doc, None)?.put(&mut d, "org");
            party(c, doc.reference("Контрагент"), None)?.put(&mut d, "partner");
        }
        "person" => {
            d.set("person", person(c, Some(id.to_vec()), "9999-12-31")?);
        }
        "ko1" | "ko2" => {
            let incoming = form == "ko1";
            let total = doc.money("СуммаДокумента");
            let rows = rows_of(c, name, &["РасшифровкаПлатежа"], id)?;
            let order = doc.text("НомерОрдера");
            if !order.is_empty() {
                d.set("number", order);
            }
            let basis = doc.text("Основание");
            let mut attachment = doc.text("Приложение");
            if attachment.is_empty() && !incoming {
                attachment = basis.clone();
            }
            let who = if incoming {
                "ПринятоОт"
            } else {
                "Выдать"
            };
            let whom = cash_person(incoming, doc.text(who), || doc.shown(c, "Контрагент"))?;
            let tax = vat(&rows);
            let accounts = cash_accounts(c, id, incoming, total, doc, &mut d)?;
            d.set("person", whom)
                .set("basis", basis)
                .set("attachment", attachment)
                .set("identity", doc.text("ПоДокументу"))
                .set("vat", money(tax))
                .list("accounts", accounts);
            amount(&mut d, doc, "total", total, c)?;
        }
        "payment" => {
            let payer = own_party(c, doc, doc.reference("СчетОрганизации"))?;
            let payee = party(
                c,
                doc.reference("Контрагент"),
                doc.reference("СчетКонтрагента"),
            )?;
            payer.put(&mut d, "payer");
            payee.put(&mut d, "payee");
            // записане в самому документі має перевагу над довідниками
            for (field, own) in [
                ("payer_name", "ТекстПлательщика"),
                ("payer_code", "КодПоЕДРПОУОрганизации"),
                ("payer_bank", "НаименованиеБанкаПлательщика"),
                ("payer_bank_code", "МФОБанкаПлательщика"),
                ("payee_name", "ТекстПолучателя"),
                ("payee_code", "КодПоЕДРПОУКонтрагента"),
                ("payee_bank", "НаименованиеБанкаПолучателя"),
                ("payee_bank_code", "МФОБанкаПолучателя"),
            ] {
                let value = doc.text(own);
                if !value.is_empty() {
                    d.set(field, value);
                }
            }
            let number = doc.text("НомерПоручения");
            if !number.is_empty() {
                d.set("number", number);
            }
            d.set("purpose", doc.text("НазначениеПлатежа"));
            amount(&mut d, doc, "total", doc.money("СуммаДокумента"), c)?;
        }
        "bill" | "act" => {
            let account = doc
                .reference("БанковскийСчетОрганизации")
                .or_else(|| doc.reference("СтруктурнаяЕдиница"));
            own_party(c, doc, account)?.put(&mut d, "org");
            party(c, doc.reference("Контрагент"), None)?.put(&mut d, "partner");
            d.set("contract", doc.shown(c, "ДоговорКонтрагента")?)
                .set("place", doc.text("МестоСоставленияДокумента"))
                .set(
                    "our_person",
                    person(c, doc.reference("ПредставительОрганизации"), &date)?,
                )
                .set("their_person", doc.text("Получил"));
            let parts: &[&str] = if kind == "act" {
                &["Услуги"]
            } else {
                &["Товары", "Услуги"]
            };
            let rows = rows_of(c, name, parts, id)?;
            priced(c, &mut d, doc, &rows)?;
        }
        "waybill" => waybill(c, &mut d, name, id, doc)?,
        "note" => {
            c.execute_batch("CREATE INDEX IF NOT EXISTS entry_doc ON entry (doc, line)")?;
            let mut q = c.prepare(&format!(
                "SELECT {ENTRY_COLUMNS} FROM entry WHERE doc = ?1 AND active = 1 ORDER BY line"
            ))?;
            let mut found = q.query([id])?;
            let mut rows = Vec::new();
            while let Some(r) = found.next()? {
                let e = entry_row(c, r)?;
                let mut row = Data::default();
                row.set("n", (rows.len() + 1).to_string())
                    .set("debit", e.debit_account)
                    .set("debit_analytics", e.debit_analytics)
                    .set("debit_quantity", e.debit_quantity)
                    .set("credit", e.credit_account)
                    .set("credit_analytics", e.credit_analytics)
                    .set("credit_quantity", e.credit_quantity)
                    .set("sum", e.amount)
                    .set("text", e.note);
                rows.push(row);
            }
            d.set("content", doc.text("Содержание"))
                .set("comment", doc.text("Комментарий"))
                .list("rows", rows);
            amount(&mut d, doc, "total", doc.money("СуммаОперации"), c)?;
        }
        "offset" => {
            party(c, doc.reference("КонтрагентДебитор"), None)?.put(&mut d, "debtor");
            party(c, doc.reference("КонтрагентКредитор"), None)?.put(&mut d, "creditor");
            let (mut receivable, mut payable) = (Vec::new(), Vec::new());
            let (mut owed_to_us, mut owed_by_us) = (0, 0);
            for r in part(c, &format!("{name}.СуммыДолга"), id)? {
                let sum = r.money("Сумма");
                let kind = r.shown(c, "ВидЗадолженности")?.to_lowercase();
                let mut row = Data::default();
                row.set("contract", r.shown(c, "ДоговорКонтрагента")?)
                    .set("deal", r.shown(c, "Сделка")?)
                    .set("sum", money(sum));
                if kind.starts_with("дебітор") {
                    owed_to_us += sum;
                    receivable.push(row);
                } else {
                    owed_by_us += sum;
                    payable.push(row);
                }
            }
            d.list("receivable", receivable)
                .list("payable", payable)
                .set("receivable_total", money(owed_to_us))
                .set("payable_total", money(owed_by_us));
            amount(&mut d, doc, "total", owed_to_us.min(owed_by_us), c)?;
        }
        "reconciliation" => reconciliation(c, &mut d, name, id, doc)?,
        "payroll" => {
            let mut rows = Vec::new();
            let mut total = 0;
            for r in part(c, &format!("{name}.Зарплата"), id)? {
                let person = object(c, r.reference("ФизическоеЛицо"))?;
                let sum = r.money("КВыплате");
                total += sum;
                let mut row = Data::default();
                row.set("n", (rows.len() + 1).to_string())
                    .set("person", person.text("Description"))
                    .set("tax_code", person.text("КодПоДРФО"))
                    .set("staff_number", r.text("ТабельныйНомер"))
                    .set("account", r.text("НомерЛицевогоСчета"))
                    .set("sum", money(sum));
                rows.push(row);
            }
            for (field, own) in [
                ("director", "Руководитель"),
                ("accountant", "ГлавныйБухгалтер"),
            ] {
                let name = person(c, doc.reference(own), &date)?;
                if !name.is_empty() {
                    d.set(field, name);
                }
            }
            if name.ends_with("Кассу") {
                d.list("cash_pages", cash_pages(&rows));
            }
            d.set("count", rows.len().to_string())
                .list("rows", rows)
                .set("month", words::month(&doc.text("ПериодРегистрации")))
                .flag("cash", name.ends_with("Кассу"));
            amount(&mut d, doc, "total", total, c)?;
        }
        "income" => {
            let who = doc
                .reference("ФизЛицо")
                .or_else(|| doc.reference("Сотрудник"));
            let employee = object(c, doc.reference("Сотрудник"))?;
            let who_person = object(
                c,
                doc.reference("ФизЛицо")
                    .or_else(|| employee.reference("ФизическоеЛицо")),
            )?;
            let mut full = who_person.text("ФИО");
            if full.is_empty() {
                full = who_person.text("Description");
            }
            if full.is_empty() {
                full = person(c, who, &date)?;
            }
            let columns = [
                ("income", "СовокупныйДоход"),
                ("tax", "НДФЛ"),
                ("levy", "ВоенныйСбор"),
                ("deducted", "Удержания"),
                ("paid", "Выплачено"),
            ];
            let lines = part(c, &format!("{name}.Доходы"), id)?;
            let mut totals = [0i64; 5];
            let rows = lines
                .iter()
                .map(|r| {
                    let mut row = Data::default();
                    row.set("month", words::month(&r.text("Период")));
                    for (i, (field, own)) in columns.iter().enumerate() {
                        totals[i] += r.money(own);
                        row.set(field, money(r.money(own)));
                    }
                    row
                })
                .collect();
            // порожні колонки не друкуються
            for (i, (field, _)) in columns.iter().enumerate() {
                d.flag(&format!("has_{field}"), totals[i] != 0)
                    .set(&format!("total_{field}"), money(totals[i]));
            }
            d.list("rows", rows)
                .set("person", full)
                .set("tax_code", who_person.text("КодПоДРФО"))
                .set(
                    "from",
                    crate::date_ua(doc.text("ДатаНач").get(..10).unwrap_or_default()),
                )
                .set(
                    "to",
                    crate::date_ua(doc.text("ДатаКон").get(..10).unwrap_or_default()),
                )
                .set("purpose", doc.text("НазначениеСправки"));
            if let Some(who) = who_person.reference("ID") {
                d.set("address", address(c, "ФизическиеЛица", &who)?);
            }
            amount(&mut d, doc, "total", totals[0], c)?;
        }
        _ => {}
    }
    Ok(d)
}

// Для КО-1 порожнє «Прийнято від» може бути навмисним (п. 32 Положення НБУ № 148).
// Контрагент операції не завжди є особою, яка внесла готівку.
pub(super) fn cash_person(
    incoming: bool,
    entered: String,
    counterparty: impl FnOnce() -> Result<String>,
) -> Result<String> {
    if !incoming && entered.is_empty() {
        counterparty()
    } else {
        Ok(entered)
    }
}

#[test]
fn cash_person_preserves_receipt_field() {
    let other = || Ok("Контрагент".to_owned());
    assert_eq!(cash_person(true, String::new(), other).unwrap(), "");
    let name = "Вкладник";
    assert_eq!(cash_person(true, name.into(), other).unwrap(), name);
    let fallback = cash_person(false, String::new(), other).unwrap();
    assert_eq!(fallback, "Контрагент");
}

// Порожнє поле старого документа і втрачений запис довідника мають різний зміст.
fn cash_unit(name: &str, id: Option<Vec<u8>>) -> Result<Option<Vec<u8>>> {
    match (name.trim(), id) {
        ("", None) | ("грн" | "UAH", _) => Ok(None),
        ("", Some(_)) => Err(Error("Не знайдено валюту ордера в довіднику.".into())),
        (_, None) => Err(Error("Не вказано код валюти ордера.".into())),
        (_, id) => Ok(id),
    }
}

// Суму беремо з касової сторони проводки, як у касовій книзі.
fn cash_split(
    c: &Connection,
    id: &[u8],
    incoming: bool,
    unit: Option<&[u8]>,
) -> Result<Vec<(String, i64)>> {
    let (cash, other) = if incoming { ("dt", "ct") } else { ("ct", "dt") };
    c.execute_batch("CREATE INDEX IF NOT EXISTS entry_doc ON entry (doc, line)")?;
    let mut q = c.prepare(&format!(
        "SELECT a.code,
                CASE WHEN ?2 IS NULL THEN sum(e.amount)
                     WHEN count(e.fx_{cash}) = count(*) THEN sum(e.fx_{cash}) END
         FROM entry e
         JOIN account a ON a.id = e.{other}
         JOIN account k ON k.id = e.{cash} AND k.code LIKE '30%'
         WHERE e.doc = ?1 AND e.active = 1
           AND (?2 IS NULL OR e.cur_{cash} = ?2)
         GROUP BY a.code ORDER BY a.code"
    ))?;
    let mut rows = q.query((id, unit))?;
    let mut found = Vec::new();
    while let Some(row) = rows.next()? {
        let code: String = row.get(0)?;
        let value = row.get::<_, Option<i64>>(1)?.ok_or_else(|| {
            Error(format!(
                "Рахунок {code}. У проводці бракує суми у валюті ордера. Перевірте проводки."
            ))
        })?;
        found.push((code, value));
    }
    Ok(found)
}

fn split_mismatch(rows: &[(String, i64)], total: i64, posted: bool) -> bool {
    if rows.is_empty() {
        return posted;
    }
    let sum: i128 = rows.iter().map(|(_, value)| i128::from(*value)).sum();
    sum != i128::from(total)
}

#[test]
fn cash_split_checks_both_sides() -> Result<()> {
    let c = Connection::open_in_memory()?;
    c.execute_batch(
        "CREATE TABLE account(id, code);
         CREATE TABLE entry(doc, line, active, dt, ct, amount, cur_dt, fx_dt, cur_ct, fx_ct);
         INSERT INTO account VALUES (1,'302'), (2,'361'), (3,'372');
         INSERT INTO entry VALUES
         (X'01',1,1,1,2,4000,X'02',100,NULL,NULL),
         (X'01',2,1,1,3,8000,X'02',200,NULL,NULL),
         (X'01',3,0,1,3,8000,X'02',200,NULL,NULL),
         (X'01',4,1,2,1,2000,NULL,NULL,X'02',50),
         (X'01',5,1,1,3,4000,X'03',90,NULL,NULL);",
    )?;
    let rows = cash_split(&c, &[1], true, Some(&[2]))?;
    assert_eq!(rows, vec![("361".into(), 100), ("372".into(), 200)]);
    assert!(!split_mismatch(&rows, 300, true));
    assert!(split_mismatch(&rows, 301, true));
    assert!(!split_mismatch(&[], 300, false));
    assert!(split_mismatch(&[], 300, true));
    assert_eq!(cash_split(&c, &[1], false, Some(&[2]))?[0].1, 50);
    assert_eq!(cash_split(&c, &[1], false, None)?[0].1, 2000);
    // SQL SUM пропускає NULL. Частковий підсумок не можна видавати за повний.
    c.execute_batch(
        "INSERT INTO entry VALUES (X'01',6,1,1,2,6000,X'02',NULL,NULL,NULL);
         UPDATE entry SET fx_ct = NULL WHERE line = 4;",
    )?;
    for incoming in [true, false] {
        let error = cash_split(&c, &[1], incoming, Some(&[2])).unwrap_err();
        assert!(error.to_string().contains("бракує суми"));
    }
    assert_eq!(cash_split(&c, &[1], true, None)?[0].1, 10000);
    c.execute_batch("UPDATE entry SET fx_dt = 0 WHERE line = 6;")?;
    assert_eq!(cash_split(&c, &[1], true, Some(&[2]))?[0].1, 100);
    Ok(())
}

#[test]
fn cash_unit_distinguishes_missing_reference_from_local_currency() -> Result<()> {
    assert_eq!(cash_unit("", None)?, None);
    assert_eq!(cash_unit("UAH", Some(vec![1]))?, None);
    assert_eq!(cash_unit("USD", Some(vec![2]))?, Some(vec![2]));
    assert!(cash_unit("", Some(vec![2])).is_err());
    assert!(cash_unit("EUR", None).is_err());
    Ok(())
}

// Залишаємо місце для підписів та підсумку на кожному аркуші.
// Старі власні шаблони можуть і далі використовувати суцільний список rows.
pub(super) fn cash_pages(rows: &[Data]) -> Vec<Data> {
    let mut pages = Vec::new();
    for chunk in rows.chunks(12) {
        let mut page = Data::default();
        page.list("people", chunk.to_vec());
        pages.push(page);
    }
    if pages.is_empty() {
        pages.push(Data::default());
    }
    if let Some(last) = pages.last_mut() {
        last.flag("last_page", true);
    }
    pages
}
