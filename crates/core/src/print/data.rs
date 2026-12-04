//! Які дані отримує кожна форма. Назви полів — ті самі, що в бланках.
use super::record::{self, object, on_date, part, title, Record};
use super::template::Data;
use super::words;
use crate::{card::entry_row, card::ENTRY_COLUMNS, scaled};
use oblik_storage::rusqlite::Connection;
use oblik_storage::Result;

fn money(kopecks: i64) -> String {
    scaled(kopecks, 2)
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
        "waybill" if name == "РеализацияТоваровУслуг" => has("Товары")?,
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

impl Party {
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

/// Номер, дата, організація та відповідальні особи.
fn header(c: &Connection, doc: &Record) -> Result<Data> {
    let mut d = Data::default();
    let date = doc.text("Date_Time");
    d.set("number", doc.text("Number"))
        .set("date", words::date(&date))
        .set("day", crate::date_ua(date.get(..10).unwrap_or_default()))
        .flag("deleted", doc.flag("Marked"));
    let organization = doc.reference("Организация");
    party(c, organization.clone(), None)?.put(&mut d, "org");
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
) -> Result<Vec<Data>> {
    let (cash, other) = if incoming { ("dt", "ct") } else { ("ct", "dt") };
    c.execute_batch("CREATE INDEX IF NOT EXISTS entry_doc ON entry (doc, line)")?;
    let mut q = c.prepare(&format!(
        "SELECT a.code, sum(e.amount) FROM entry e
         JOIN account a ON a.id = e.{other}
         JOIN account k ON k.id = e.{cash} AND k.code LIKE '30%'
         WHERE e.doc = ?1 AND e.active = 1 GROUP BY a.code ORDER BY a.code"
    ))?;
    let mut found: Vec<(String, i64)> = q
        .query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<std::result::Result<_, _>>()?;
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
        _ => (
            "Накладна на списання",
            &["Товары", "БланкиСтрогогоУчета"],
            false,
        ),
    };
    let org = party(
        c,
        doc.reference("Организация"),
        doc.reference("БанковскийСчетОрганизации"),
    )?;
    let (from, to) = match name {
        "РеализацияТоваровУслуг" => {
            (org.name.clone(), counterparty.name.clone())
        }
        "ПоступлениеТоваровУслуг" => {
            (counterparty.name.clone(), org.name.clone())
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
    let org = d_name(c, doc.reference("Организация"))?;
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

fn d_name(c: &Connection, id: Option<Vec<u8>>) -> Result<String> {
    Ok(party(c, id, None)?.name)
}

pub fn collect(c: &Connection, form: &str, name: &str, id: &[u8], doc: &Record) -> Result<Data> {
    let mut d = header(c, doc)?;
    // довідки, акти звірки та ручні операції не проводяться
    let posted = !matches!(
        name,
        "ОперацияБух" | "СправкаОДоходах" | "АктСверкиВзаиморасчетов"
    );
    d.flag("draft", posted && !doc.flag("Posted"));
    let date = doc.text("Date_Time");
    match form {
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
            let mut whom = doc.text(who);
            if whom.is_empty() {
                whom = doc.shown(c, "Контрагент")?;
            }
            let tax = vat(&rows);
            d.set("person", whom)
                .set("basis", basis)
                .set("attachment", attachment)
                .set("identity", doc.text("ПоДокументу"))
                .set("vat", money(tax))
                .list("accounts", cash_accounts(c, id, incoming, total, doc)?);
            amount(&mut d, doc, "total", total, c)?;
        }
        "payment" => {
            let payer = party(
                c,
                doc.reference("Организация"),
                doc.reference("СчетОрганизации"),
            )?;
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
            party(c, doc.reference("Организация"), account)?.put(&mut d, "org");
            party(c, doc.reference("Контрагент"), None)?.put(&mut d, "partner");
            d.set("contract", doc.shown(c, "ДоговорКонтрагента")?)
                .set("place", doc.text("МестоСоставленияДокумента"))
                .set(
                    "our_person",
                    person(c, doc.reference("ПредставительОрганизации"), &date)?,
                )
                .set("their_person", doc.text("Получил"));
            let parts: &[&str] = if form == "act" {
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
            amount(&mut d, doc, "total", totals[0], c)?;
        }
        _ => {}
    }
    Ok(d)
}
