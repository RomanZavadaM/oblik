//! Касова книга (КО-4) та журнал реєстрації касових ордерів (КО-3) за проводками рахунку
//! готівки. Нумерація аркушів починається з нового року.
use crate::{date_ua, meta, money, presentation};
use oblik_storage::rusqlite::{types::Value, Connection, OptionalExtension};
use oblik_storage::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const RECEIPT: &str = "ПриходныйКассовыйОрдер";
const EXPENSE: &str = "РасходныйКассовыйОрдер";

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct CashLine {
    /// Номер касового ордера (або назва документа, якщо це не ордер).
    pub number: String,
    /// Від кого отримано чи кому видано.
    pub party: String,
    /// Кореспондуючі рахунки.
    pub accounts: String,
    pub income: i64,
    pub expense: i64,
}

#[derive(Debug, Serialize)]
pub struct CashDay {
    pub date: String,
    /// Номер аркуша з початку року.
    pub sheet: usize,
    pub opening: i64,
    pub lines: Vec<CashLine>,
    pub income: i64,
    pub expense: i64,
    pub closing: i64,
}

/// Готові до друку форми за період.
#[derive(Debug, Serialize)]
pub struct CashForms {
    pub book: String,
    pub journal: String,
    pub days: usize,
    pub shortage: Option<String>,
}

/// Параметри конкретного друку. У базі не зберігаються.
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct CashOptions {
    pub first: usize,
    pub limit: usize,
    pub currency: String,
    #[serde(default)]
    pub organization: String,
}

#[derive(Serialize)]
pub struct OrderCheck {
    pub company: String,
    pub incoming: bool,
    pub checked: usize,
    pub findings: Vec<OrderFinding>,
}

#[derive(Serialize)]
pub struct OrderFinding {
    pub issue: &'static str,
    pub number: String,
    pub date: String,
    pub id: String,
}

/// За рік, незалежно від періоду друку книги. Не прирівнюємо номер документа
/// до номера ордера. Непроведений документ теж займає свій номер.
pub fn check_orders(c: &Connection, year: &str) -> Result<Vec<OrderCheck>> {
    if year.len() != 4 || !year.bytes().all(|b| b.is_ascii_digit()) {
        return Err(Error("Вкажіть рік.".into()));
    }
    let mut checks = Vec::new();
    for (kind, incoming) in [(RECEIPT, true), (EXPENSE, false)] {
        let Some(t) = meta::table(c, kind, None)? else {
            continue;
        };
        let date = t.sql("Date_Time");
        let mut q = c.prepare(&format!(
            "SELECT {}, {}, {date}, trim(ifnull(CAST({} AS TEXT),''))
             FROM t{} WHERE substr({date},1,4)=?1 AND ifnull({},0)=0 ORDER BY {date}, rowid",
            t.sql("Организация"),
            t.sql("ID"),
            t.sql("НомерОрдера"),
            t.id,
            t.sql("Marked"),
        ))?;
        let mut rows = q.query([year])?;
        let mut groups = BTreeMap::<Option<Vec<u8>>, Vec<OrderFinding>>::new();
        while let Some(row) = rows.next()? {
            let id: Vec<u8> = row.get(1)?;
            groups.entry(row.get(0)?).or_default().push(OrderFinding {
                issue: "duplicate",
                number: row.get(3)?,
                date: date_ua(&row.get::<_, String>(2)?),
                id: crate::hex(&id),
            });
        }
        for (org, orders) in groups {
            let company = match org {
                Some(id) => presentation(c, &id)?,
                None => String::new(),
            };
            let checked = orders.len();
            let mut findings = Vec::new();
            // «001» і «1» мають одне числове значення. У звіті лишаємо
            // обидва оригінальні написи, щоб бухгалтер міг відкрити кожен
            // ордер. Автоматична заміна номера порушила б зв’язок з паперовим
            // примірником. Номер з префіксом потребує окремої перевірки.
            let mut numbers = BTreeMap::<u64, Vec<OrderFinding>>::new();
            for mut order in orders {
                let n = order.number.parse::<u64>().unwrap_or_default();
                if n == 0 || !order.number.bytes().all(|b| b.is_ascii_digit()) {
                    order.issue = "invalid";
                    findings.push(order);
                } else {
                    numbers.entry(n).or_default().push(order);
                }
            }
            // Якщо є 1 і 50000, одна підказка «2–49999» корисніша за
            // тисячі порожніх рядків. Після останнього номера не вгадуємо,
            // скільки ордерів мало бути до кінця року.
            let mut previous = 0;
            for (n, group) in numbers {
                if n - previous > 1 {
                    let number = if n - previous == 2 {
                        (n - 1).to_string()
                    } else {
                        format!("{}–{}", previous + 1, n - 1)
                    };
                    findings.push(OrderFinding {
                        issue: "gap",
                        number,
                        date: String::new(),
                        id: String::new(),
                    });
                }
                if group.len() > 1 {
                    findings.extend(group);
                }
                previous = n;
            }
            checks.push(OrderCheck {
                company,
                incoming,
                checked,
                findings,
            });
        }
    }
    Ok(checks)
}

pub fn cash_organizations(c: &Connection) -> Result<Vec<(String, String)>> {
    let mut query = c.prepare(
        "SELECT DISTINCT e.org FROM entry e
         WHERE e.active=1 AND EXISTS (
             SELECT 1 FROM account a WHERE a.id IN (e.dt,e.ct)
               AND (a.code='30' OR a.code LIKE '301%' OR a.code LIKE '302%'))",
    )?;
    let mut out = Vec::new();
    for row in query.query_map([], |r| r.get::<_, Option<Vec<u8>>>(0))? {
        match row? {
            Some(id) => out.push((crate::hex(&id), presentation(c, &id)?)),
            None => out.push(("-".into(), String::new())),
        }
    }
    out.sort();
    Ok(out)
}

fn cash_org(c: &Connection, options: &CashOptions) -> Result<Option<Vec<u8>>> {
    let key = if options.organization.is_empty() {
        let mut list = cash_organizations(c)?;
        if list.len() > 1 {
            return Err(Error("Виберіть організацію каси.".into()));
        }
        list.pop().map(|v| v.0).unwrap_or_default()
    } else {
        options.organization.clone()
    };
    if key == "-" || key.is_empty() {
        Ok(None)
    } else {
        Ok(Some(crate::unhex(&key)?))
    }
}

pub fn cash_currencies(c: &Connection) -> Result<Vec<(String, String)>> {
    let mut query = c.prepare(
        "SELECT cur_dt FROM entry JOIN account ON dt = account.id
         WHERE entry.active = 1 AND account.code LIKE '302%' AND cur_dt IS NOT NULL
         UNION SELECT cur_ct FROM entry JOIN account ON ct = account.id
         WHERE entry.active = 1 AND account.code LIKE '302%' AND cur_ct IS NOT NULL",
    )?;
    let mut out = Vec::new();
    for row in query.query_map([], |r| r.get::<_, Vec<u8>>(0))? {
        let id = row?;
        if id.iter().any(|b| *b != 0) {
            out.push((crate::hex(&id), presentation(c, &id)?));
        }
    }
    out.sort_by(|a, b| a.1.cmp(&b.1));
    Ok(out)
}

/// Контроль у транзакції після заміни старих проводок новими.
/// Порівнюємо ту саму організацію і той самий гривневий рахунок на час документа.
pub(crate) fn negative_after(c: &Connection, document: &[u8]) -> Result<Option<i64>> {
    let mut query = c.prepare(
        "SELECT DISTINCT e.ct, e.org, e.period FROM entry e JOIN account a ON a.id=e.ct
         WHERE e.doc=?1 AND e.active=1 AND (a.code='30' OR a.code LIKE '301%')",
    )?;
    let mut rows = query.query([document])?;
    let mut lowest = 0;
    let mut sum = c.prepare(
        "SELECT coalesce(sum((CASE WHEN dt=?1 THEN amount ELSE 0 END)
                        - (CASE WHEN ct=?1 THEN amount ELSE 0 END)),0)
         FROM entry WHERE active=1 AND org IS ?2 AND period<=?3 AND (dt=?1 OR ct=?1)",
    )?;
    while let Some(row) = rows.next()? {
        let account: Vec<u8> = row.get(0)?;
        let org: Option<Vec<u8>> = row.get(1)?;
        let time: String = row.get(2)?;
        let balance: i64 = sum.query_row((account, org, time), |r| r.get(0))?;
        lowest = lowest.min(balance);
    }
    Ok((lowest < 0).then_some(lowest))
}

fn cash_accounts(c: &Connection, foreign: bool) -> Result<Vec<Vec<u8>>> {
    // Не домішувати валютну касу до гривневої за відсутності 301.
    let patterns: &[&str] = if foreign { &["302%"] } else { &["301%", "30"] };
    for pattern in patterns {
        let found: Vec<Vec<u8>> = c
            .prepare("SELECT id FROM account WHERE code LIKE ?1")?
            .query_map([pattern], |r| r.get(0))?
            .collect::<std::result::Result<_, _>>()?;
        if !found.is_empty() {
            return Ok(found);
        }
    }
    Err(Error("У плані рахунків немає рахунку готівки.".into()))
}

fn code(c: &Connection, account: &[u8]) -> Result<String> {
    Ok(c.prepare_cached("SELECT code FROM account WHERE id = ?1")?
        .query_row([account], |r| r.get(0))
        .optional()?
        .unwrap_or_default())
}

/// Номер ордера та контрагент (або вільний текст) з шапки документа.
fn header(c: &Connection, document: &[u8], incoming: bool) -> Result<(String, String)> {
    let (kind, person) = if incoming {
        (RECEIPT, "ПринятоОт")
    } else {
        (EXPENSE, "Выдать")
    };
    if let Some(table) = meta::table(c, kind, None)? {
        let id = Value::Blob(document.to_vec());
        if let Some(row) = table.rows(c, "ID", &id)?.pop() {
            let line = |name: &str| match row.get(name) {
                Some(Value::Text(t)) => t.trim().to_string(),
                _ => String::new(),
            };
            let mut number = line("НомерОрдера");
            if number.is_empty() {
                number = line("Number");
            }
            let mut party = line(person);
            if party.is_empty() {
                if let Some(Value::Blob(b)) = row.get("Контрагент") {
                    party = presentation(c, b)?;
                }
            }
            return Ok((number, party));
        }
    }
    Ok((presentation(c, document)?, String::new()))
}

/// Дні з рухом готівки за період, із залишками та номерами аркушів.
pub fn cash_days(c: &Connection, from: &str, to: &str) -> Result<Vec<CashDay>> {
    collect_days(c, from, to, &CashOptions::default())
}

fn collect_days(
    c: &Connection,
    from: &str,
    to: &str,
    options: &CashOptions,
) -> Result<Vec<CashDay>> {
    // Відбір підприємства потрібний і для давніх проводок. Наприклад,
    // виплата в січні має зменшити залишок цієї каси на 31 грудня.
    // Відбір лише готових рядків січня залишив би спільне початкове сальдо.
    let organization = cash_org(c, options)?;
    let currency = crate::unhex(&options.currency)?;
    let foreign = !currency.is_empty();
    let accounts = cash_accounts(c, foreign)?;
    let is_cash = |a: &Option<Vec<u8>>| a.as_ref().is_some_and(|a| accounts.contains(a));
    let mut query = c.prepare(
        "SELECT substr(period, 1, 10), doc, dt, ct, amount,
                cur_dt, cur_ct, fx_dt, fx_ct FROM entry
         WHERE active = 1 AND org IS ?2 AND substr(period, 1, 10) <= ?1 ORDER BY period, rowid",
    )?;
    let mut rows = query.query((to, organization))?;
    let mut balance = 0i64;
    let mut year = String::new();
    let mut sheet = 0usize;
    let mut last = String::new();
    let mut seen = std::collections::HashSet::new();
    let mut days: BTreeMap<String, CashDay> = BTreeMap::new();
    // порядок документів у дні та чи це прихід
    let mut places: BTreeMap<(String, Vec<u8>, bool), usize> = BTreeMap::new();
    while let Some(r) = rows.next()? {
        let date: String = r.get(0)?;
        let document: Option<Vec<u8>> = r.get(1)?;
        let dt: Option<Vec<u8>> = r.get(2)?;
        let ct: Option<Vec<u8>> = r.get(3)?;
        let mut incoming = is_cash(&dt);
        let mut outgoing = is_cash(&ct);
        if foreign {
            incoming &= r.get::<_, Option<Vec<u8>>>(5)?.as_ref() == Some(&currency);
            outgoing &= r.get::<_, Option<Vec<u8>>>(6)?.as_ref() == Some(&currency);
        }
        // переміщення між касовими субрахунками залишок не міняє
        if incoming == outgoing {
            continue;
        }
        let amount: i64 = if foreign {
            r.get::<_, Option<i64>>(if incoming { 7 } else { 8 })?
                .ok_or_else(|| Error("Немає валютної суми проводки.".into()))?
        } else {
            r.get(4)?
        };
        if date != last {
            if date.get(..4) != Some(year.as_str()) {
                year = date.get(..4).unwrap_or_default().to_string();
                sheet = options.first.max(1);
            } else {
                sheet += seen.len().div_ceil(options.limit.max(1)).max(1);
            }
            seen.clear();
            last = date.clone();
        }
        if options.limit > 0 {
            seen.insert((document.clone(), incoming));
        }
        let signed = if incoming { amount } else { -amount };
        if date.as_str() >= from {
            let day = days.entry(date.clone()).or_insert_with(|| CashDay {
                date: date.clone(),
                sheet,
                opening: balance,
                lines: Vec::new(),
                income: 0,
                expense: 0,
                closing: balance,
            });
            let document = document.unwrap_or_default();
            let key = (date.clone(), document.clone(), incoming);
            let at = match places.get(&key) {
                Some(at) => *at,
                None => {
                    let (number, party) = header(c, &document, incoming)?;
                    day.lines.push(CashLine {
                        number,
                        party,
                        accounts: String::new(),
                        income: 0,
                        expense: 0,
                    });
                    places.insert(key, day.lines.len() - 1);
                    day.lines.len() - 1
                }
            };
            let other = if incoming { &ct } else { &dt };
            let other = code(c, other.as_deref().unwrap_or_default())?;
            let line = &mut day.lines[at];
            if !other.is_empty() && !line.accounts.split(", ").any(|a| a == other) {
                if !line.accounts.is_empty() {
                    line.accounts.push_str(", ");
                }
                line.accounts.push_str(&other);
            }
            if incoming {
                line.income += amount;
                day.income += amount;
            } else {
                line.expense += amount;
                day.expense += amount;
            }
            day.closing += signed;
        }
        balance += signed;
    }
    Ok(days.into_values().collect())
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Сума в друкованій формі: нуль показується прочерком.
fn cell(kopecks: i64) -> String {
    if kopecks == 0 {
        "—".to_string()
    } else {
        money(kopecks)
    }
}

fn split_sheets(days: &[CashDay], limit: usize) -> Vec<CashDay> {
    let mut pages = Vec::new();
    for day in days {
        let mut opening = day.opening;
        for (i, lines) in day.lines.chunks(limit).enumerate() {
            let income: i64 = lines.iter().map(|l| l.income).sum();
            let expense: i64 = lines.iter().map(|l| l.expense).sum();
            let closing = opening + income - expense;
            pages.push(CashDay {
                date: day.date.clone(),
                sheet: day.sheet + i,
                opening,
                lines: lines.to_vec(),
                income,
                expense,
                closing,
            });
            opening = closing;
        }
    }
    pages
}

fn shortage(days: &[CashDay]) -> Option<String> {
    for day in days {
        let mut balance = day.opening;
        if balance < 0 {
            return Some(date_ua(&day.date));
        }
        for line in &day.lines {
            balance += line.income - line.expense;
            if balance < 0 {
                return Some(date_ua(&day.date));
            }
        }
    }
    None
}

fn book(org: &str, days: &[CashDay]) -> String {
    let mut out = String::from("<style>@page { size: A4; margin: 12mm; }</style>");
    for (i, day) in days.iter().enumerate() {
        let continued = i > 0 && days[i - 1].date == day.date;
        let more = days.get(i + 1).is_some_and(|next| next.date == day.date);
        let start = if continued {
            "Перенесено з попереднього аркуша"
        } else {
            "Залишок на початок дня"
        };
        let total = if continued || more {
            "Разом за аркуш"
        } else {
            "Разом за день"
        };
        let end = if more {
            "До перенесення"
        } else {
            "Залишок на кінець дня"
        };
        let orders_in = day.lines.iter().filter(|l| l.income != 0).count();
        let orders_out = day.lines.iter().filter(|l| l.expense != 0).count();
        let break_before = if i == 0 {
            ""
        } else {
            " style=\"page-break-before: always\""
        };
        out.push_str(&format!(
            "<div{break_before}><p class=\"note\">Типова форма № КО-4</p><p><b>{}</b></p>\
             <h2>Касова книга за {} — аркуш {}</h2><table class=\"grid\"><thead><tr>\
             <th>Номер документа</th><th>Від кого отримано чи кому видано</th>\
             <th>Кореспондуючий рахунок</th><th>Надходження</th><th>Видаток</th></tr></thead>\
             <tr><td colspan=\"3\"><b>{start}</b></td>\
             <td class=\"num\"><b>{}</b></td><td></td></tr>",
            escape(org),
            date_ua(&day.date),
            day.sheet,
            cell(day.opening)
        ));
        for line in &day.lines {
            out.push_str(&format!(
                "<tr><td class=\"center\">{}</td><td>{}</td><td class=\"center\">{}</td>\
                 <td class=\"num\">{}</td><td class=\"num\">{}</td></tr>",
                escape(&line.number),
                escape(&line.party),
                escape(&line.accounts),
                cell(line.income),
                cell(line.expense)
            ));
        }
        out.push_str(&format!(
            "<tr><td colspan=\"3\"><b>{total}</b></td><td class=\"num\"><b>{}</b></td>\
             <td class=\"num\"><b>{}</b></td></tr>\
             <tr><td colspan=\"3\"><b>{end}</b></td>\
             <td class=\"num\"><b>{}</b></td><td></td></tr></table>\
             <p>Прибуткових ордерів: {orders_in}, видаткових: {orders_out}.</p>\
             <p class=\"sign\">Касир <span class=\"line\"></span></p>\
             <p class=\"sign\">Бухгалтер <span class=\"line\"></span></p></div>",
            cell(day.income),
            cell(day.expense),
            cell(day.closing)
        ));
    }
    out
}

fn journal(org: &str, from: &str, to: &str, days: &[CashDay]) -> String {
    let mut out = format!(
        "<style>@page {{ size: A4; margin: 12mm; }}</style>\
         <p class=\"note\">Типова форма № КО-3</p><p><b>{}</b></p>\
         <h2>Журнал реєстрації прибуткових і видаткових касових документів<br>\
         <small>з {} по {}</small></h2>",
        escape(org),
        date_ua(from),
        date_ua(to)
    );
    for (title, incoming) in [("Прибуткові", true), ("Видаткові", false)] {
        out.push_str(&format!(
            "<h3>{title}</h3><table class=\"grid\"><thead><tr><th>Дата</th><th>Номер</th>\
             <th>Сума</th><th>Від кого чи кому</th></tr></thead>"
        ));
        let mut total = 0;
        for day in days {
            for line in &day.lines {
                let amount = if incoming { line.income } else { line.expense };
                if amount == 0 {
                    continue;
                }
                total += amount;
                out.push_str(&format!(
                    "<tr><td class=\"center\">{}</td><td class=\"center\">{}</td>\
                     <td class=\"num\">{}</td><td>{}</td></tr>",
                    date_ua(&day.date),
                    escape(&line.number),
                    money(amount),
                    escape(&line.party)
                ));
            }
        }
        out.push_str(&format!(
            "<tr><td colspan=\"2\"><b>Разом</b></td><td class=\"num\"><b>{}</b></td><td></td></tr></table>",
            cell(total)
        ));
    }
    out
}

pub fn cash_forms(c: &Connection, from: &str, to: &str) -> Result<CashForms> {
    cash_report(c, from, to, &CashOptions::default())
}

pub fn cash_report(
    c: &Connection,
    from: &str,
    to: &str,
    options: &CashOptions,
) -> Result<CashForms> {
    if options.first > 999999 || options.limit > 9999 || from > to {
        return Err(Error("Перевірте період і нумерацію аркушів.".into()));
    }
    let days = collect_days(c, from, to, options)?;
    if days.is_empty() {
        return Err(Error("За цей період руху готівки немає.".into()));
    }
    let mut org = match cash_org(c, options)? {
        Some(id) => presentation(c, &id)?,
        None => String::new(),
    };
    if !options.currency.is_empty() {
        let name = presentation(c, &crate::unhex(&options.currency)?)?;
        org.push_str(&format!(" — {name}"));
    }
    let pages = if options.limit == 0 {
        book(&org, &days)
    } else {
        book(&org, &split_sheets(&days, options.limit))
    };
    Ok(CashForms {
        shortage: shortage(&days),
        book: pages,
        journal: journal(&org, from, to, &days),
        days: days.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn negative_balance_ignores_other_companies_later_income_and_inactive_rows() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cash.oblik");
        oblik_storage::create(&path).unwrap();
        let c = oblik_storage::open(&path).unwrap();
        c.execute_batch(
            "INSERT INTO account VALUES (x'01','301','A',NULL,'301',0);
             INSERT INTO entry (period,doc,line,dt,ct,amount,active,org) VALUES
             ('2026-01-01',x'01',1,x'01',x'02',100,1,x'01'),
             ('2026-01-01',x'02',1,x'01',x'02',500,1,x'02'),
             ('2026-01-01',x'03',1,x'01',x'02',500,0,x'01'),
             ('2026-01-02',x'04',1,x'02',x'01',150,1,x'01'),
             ('2026-01-03',x'05',1,x'01',x'02',500,1,x'01');",
        )
        .unwrap();
        assert_eq!(negative_after(&c, &[4]).unwrap(), Some(-50));
        assert_eq!(negative_after(&c, &[1]).unwrap(), None);
        c.execute("UPDATE entry SET amount=100 WHERE doc=x'04'", [])
            .unwrap();
        assert_eq!(negative_after(&c, &[4]).unwrap(), None);
    }

    #[test]
    fn balances_sheets_and_lines_by_day() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.oblik");
        oblik_storage::create(&path).unwrap();
        let c = oblik_storage::open(&path).unwrap();
        c.execute_batch(
            "INSERT INTO account VALUES (x'01','301','Каса',NULL,'301',0),
                 (x'02','361','Покупці',NULL,'361',0), (x'03','311','Банк',NULL,'311',0);
             INSERT INTO entry (period,doc,line,dt,ct,amount,active) VALUES
                 ('2025-12-30 10:00:00',x'aa',1,x'01',x'02',1000,1),
                 ('2026-01-02 10:00:00',x'bb',1,x'01',x'02',500,1),
                 ('2026-01-02 10:00:00',x'bb',2,x'01',x'02',200,1),
                 ('2026-01-02 12:00:00',x'cc',1,x'03',x'01',1500,1),
                 ('2026-01-05 09:00:00',x'dd',1,x'01',x'02',50,1),
                 ('2026-01-05 09:00:00',x'ee',1,x'01',x'02',999,0);",
        )
        .unwrap();
        let days = cash_days(&c, "2026-01-01", "2026-01-31").unwrap();
        assert_eq!(days.len(), 2);
        assert_eq!((days[0].sheet, days[1].sheet), (1, 2));
        assert_eq!((days[0].opening, days[0].closing), (1000, 200));
        assert_eq!((days[0].income, days[0].expense), (700, 1500));
        // дві проводки одного ордера — один рядок
        assert_eq!(days[0].lines.len(), 2);
        assert_eq!(days[0].lines[0].accounts, "361");
        assert_eq!(days[0].lines[1].accounts, "311");
        assert_eq!((days[1].opening, days[1].closing), (200, 250));
        let opts = CashOptions {
            first: 9,
            limit: 1,
            currency: String::new(),
            organization: String::new(),
        };
        let later = collect_days(&c, "2026-01-05", "2026-01-31", &opts).unwrap();
        assert_eq!(later[0].sheet, 11);
        let pages = split_sheets(&days[..1], 1);
        assert_eq!(pages.len(), 2);
        assert_eq!(pages[0].closing, pages[1].opening);
        assert_eq!(pages[1].closing, 200);
        assert!(shortage(&pages).is_none());
        // попередній рік має власну нумерацію
        let old = cash_days(&c, "2025-01-01", "2025-12-31").unwrap();
        assert_eq!(old[0].sheet, 1);
        let forms = cash_forms(&c, "2026-01-01", "2026-01-31").unwrap();
        assert!(forms.book.contains("КО-4") && forms.journal.contains("КО-3"));
        assert!(cash_forms(&c, "2027-01-01", "2027-01-31").is_err());
        c.execute_batch(
            "INSERT INTO account VALUES (x'04','302','FX',NULL,'302',0);
             INSERT INTO entry (period,doc,line,dt,ct,amount,active,cur_dt,cur_ct,fx_dt,fx_ct)
             VALUES ('2026-01-06',x'10',1,x'03',x'04',900,1,NULL,x'01',NULL,20),
                    ('2026-01-07',x'11',1,x'04',x'02',800,1,x'02',NULL,30,NULL),
                    ('2026-01-08',x'12',1,x'04',x'02',700,1,x'01',NULL,40,NULL);",
        )
        .unwrap();
        assert_eq!(cash_currencies(&c).unwrap().len(), 2);
        let fx = CashOptions {
            currency: "01".into(),
            ..CashOptions::default()
        };
        let foreign = collect_days(&c, "2026-01-01", "2026-01-31", &fx).unwrap();
        assert_eq!(foreign.len(), 2);
        assert_eq!(foreign[1].closing, 20);
        assert!(shortage(&foreign).is_some());
        assert_eq!(cash_days(&c, "2026-01-01", "2026-01-31").unwrap().len(), 2);

        c.execute_batch("UPDATE entry SET org=x'08' WHERE doc=x'aa'")
            .unwrap();
        assert_eq!(cash_organizations(&c).unwrap().len(), 2);
        assert!(cash_days(&c, "2026-01-01", "2026-01-31").is_err());
        let separate = CashOptions {
            organization: "-".into(),
            ..CashOptions::default()
        };
        let own = collect_days(&c, "2026-01-01", "2026-01-31", &separate).unwrap();
        assert_eq!((own[0].opening, own[0].closing), (0, -800));
    }
}
