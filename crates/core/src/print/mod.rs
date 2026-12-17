//! Друковані форми: які є в документа, які дані вони отримують і за яким бланком друкуються.
mod data;
mod generic;
mod hours;
mod record;
pub(crate) mod template;
mod words;

use crate::{links, unhex};
use oblik_storage::rusqlite::{Connection, OptionalExtension};
use oblik_storage::{Error, Result};
use serde::Serialize;
use std::path::Path;

struct Layout {
    id: &'static str,
    title: &'static str,
    documents: &'static [&'static str],
    template: &'static str,
}

macro_rules! layout {
    ($id:literal, $title:literal, $($document:literal)|+) => {
        Layout {
            id: $id,
            title: $title,
            documents: &[$($document),+],
            template: include_str!(concat!("../../forms/", $id, ".html")),
        }
    };
}

const LAYOUTS: &[Layout] = &[
    layout!(
        "ko1",
        "Прибутковий касовий ордер (КО-1)",
        "ПриходныйКассовыйОрдер"
    ),
    layout!(
        "ko2",
        "Видатковий касовий ордер (КО-2)",
        "РасходныйКассовыйОрдер"
    ),
    layout!("payment", "Платіжна інструкція", "ПлатежноеПоручение"),
    layout!("bill", "Рахунок на оплату", "СчетНаОплатуПокупателю"),
    layout!(
        "act",
        "Акт наданих послуг",
        "РеализацияТоваровУслуг" | "АктОбОказанииПроизводственныхУслуг"
    ),
    layout!(
        "waybill",
        "Накладна",
        "РеализацияТоваровУслуг"
            | "ПоступлениеТоваровУслуг"
            | "ПеремещениеТоваров"
            | "СписаниеТоваров"
            | "ОприходованиеТоваров"
            | "ВозвратТоваровПоставщику"
    ),
    layout!("note", "Бухгалтерська довідка", "ОперацияБух"),
    layout!("offset", "Акт взаємозаліку", "КорректировкаДолга"),
    layout!("reconciliation", "Акт звірки", "АктСверкиВзаиморасчетов"),
    layout!(
        "payroll",
        "Відомість на виплату зарплати",
        "ВедомостьНаВыплатуЗарплатыВКассу" | "ВедомостьНаВыплатуЗарплатыВБанк"
    ),
    layout!("income", "Довідка про доходи", "СправкаОДоходах"),
    layout!("advance", "Авансовий звіт", "АвансовыйОтчет"),
    layout!("taxinvoice", "Податкова накладна", "НалоговаяНакладная"),
    layout!("payslip", "Розрахунковий листок", "НачислениеЗарплаты"),
    layout!("pdfo", "Відомість ПДФО", "НачислениеЗарплаты"),
    layout!(
        "timesheet",
        "Відпрацьований час (П-5)",
        "НачислениеЗарплаты"
    ),
    layout!(
        "registry",
        "Відомість на виплату зарплати",
        "ВедомостьНаВыплатуЗарплаты"
    ),
    layout!(
        "registry_tax",
        "Податки з виплати зарплати",
        "ВедомостьНаВыплатуЗарплаты"
    ),
    layout!(
        "benefit",
        "Заява на пільгу з ПДФО",
        "ЗаявлениеНаПрименениеЛьготы"
    ),
    layout!("p1", "Наказ про прийняття (П-1)", "ПриемНаРаботу"),
    layout!("p4", "Наказ про звільнення (П-4)", "Увольнение"),
    layout!("person", "Дані фізичної особи", "ФизическиеЛица"),
    layout!("proxy", "Довіреність", "Доверенность"),
    layout!("proxy_blank", "Довіреність (бланк)", "Доверенность"),
    layout!(
        "ttn",
        "Товарно-транспортна накладна",
        "РеализацияТоваровУслуг"
    ),
    layout!("m11", "Вимога-накладна (М-11)", "ПеремещениеТоваров"),
    layout!(
        "m4",
        "Прибутковий ордер (М-4)",
        "ПоступлениеТоваровУслуг" | "ОприходованиеТоваров"
    ),
    layout!("bill_in", "Рахунок постачальника", "СчетНаОплатуПоставщика"),
    layout!("prices", "Зміна цін", "УстановкаЦенНоменклатуры"),
    layout!(
        "inventory",
        "Інвентаризаційний опис",
        "ИнвентаризацияТоваровНаСкладе"
    ),
    layout!(
        "inventory_diff",
        "Звіряльна відомість",
        "ИнвентаризацияТоваровНаСкладе"
    ),
    layout!(
        "os_inventory",
        "Інвентаризаційний опис ОЗ (ОЗ-9)",
        "ИнвентаризацияОС"
    ),
    layout!("os_diff", "Звіряльна відомість ОЗ", "ИнвентаризацияОС"),
    layout!("os_order", "Наказ про інвентаризацію", "ИнвентаризацияОС"),
    layout!(
        "oz1",
        "Акт приймання-передачі ОЗ (ОЗ-1)",
        "ВводВЭксплуатациюОС" | "ПередачаОС"
    ),
    layout!("oz6", "Інвентарна картка ОЗ (ОЗ-6)", "ОсновныеСредства"),
    layout!("na1", "Акт введення НМА (НА-1)", "ПринятиеКУчетуНМА"),
    layout!(
        "na2",
        "Інвентарна картка НМА (НА-2)",
        "НематериальныеАктивы"
    ),
    layout!("income_subsidy", "Довідка для субсидії", "СправкаОДоходах"),
    layout!("income_social", "Довідка для соцстраху", "СправкаОДоходах"),
    layout!("income_pension", "Довідка для пенсії", "СправкаОДоходах"),
];

#[derive(Debug, Serialize)]
pub struct PrintForm {
    pub id: &'static str,
    pub title: &'static str,
}

#[derive(Debug, Serialize)]
pub struct Printed {
    pub html: String,
    /// Узято бланк користувача, а не вбудований.
    pub own: bool,
    /// Показано форму, виправлену вручну.
    pub edited: bool,
    /// Після правки дані документа або бланк змінились.
    pub changed: bool,
    /// Поточний бланк для порівняння без вилучення ручних правок.
    pub current: Option<String>,
    pub locked: bool,
}

/// Форми, які можна надрукувати з документа.
pub fn print_forms(c: &Connection, id: &[u8]) -> Result<Vec<PrintForm>> {
    let Some((_, name)) = record::kind_of(c, id)? else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for l in LAYOUTS
        .iter()
        .filter(|l| l.documents.contains(&name.as_str()))
    {
        if data::applies(c, l.id, &name, id)? {
            out.push(PrintForm {
                id: l.id,
                title: l.title,
            });
        }
    }
    Ok(out)
}

/// Бланк користувача: `<форма>.html` або `<форма>@РРРР-ММ-ДД.html` (чинний з цієї дати).
fn own_template(dir: &Path, form: &str, date: &str) -> Result<Option<String>> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Ok(None);
    };
    let day = date.get(..10).unwrap_or(date);
    let best = entries
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            let stem = name.strip_suffix(".html")?;
            let (id, since) = stem.split_once('@').unwrap_or((stem, ""));
            (id == form && since <= day).then(|| (since.to_string(), e.path()))
        })
        .max();
    best.map(|(_, path)| {
        std::fs::read_to_string(path).map_err(|e| Error(format!("Бланк не читається: {e}")))
    })
    .transpose()
}

/// Бланк, заповнений з даних, і чи це бланк користувача.
fn fill(c: &Connection, id: &[u8], form: &str, dir: Option<&Path>) -> Result<(String, bool)> {
    let missing = || Error("Для цього документа немає такої форми.".into());
    if !print_forms(c, id)?.iter().any(|f| f.id == form) {
        return Err(missing());
    }
    let layout = LAYOUTS.iter().find(|l| l.id == form).ok_or_else(missing)?;
    let (_, name) = record::kind_of(c, id)?.ok_or_else(missing)?;
    let doc = record::object(c, Some(id.to_vec()))?;
    let values = data::collect(c, layout.id, &name, id, &doc)?;
    let own = match dir {
        Some(dir) => own_template(dir, form, &doc.text("Date_Time"))?,
        None => None,
    };
    let html = match own.as_deref() {
        Some(custom) if matches!(form, "ko1" | "ko2") => custom_cash(custom, &values)?,
        _ => template::render(own.as_deref().unwrap_or(layout.template), &values)?,
    };
    Ok((html, own.is_some()))
}

// Якщо старий бланк не реагує на розбіжність, додаємо видиме попередження.
// Власний текст попередження залишаємо без дублювання.
fn custom_cash(custom: &str, values: &template::Data) -> Result<String> {
    let html = template::render(custom, values)?;
    let warning = "{{#cash_mismatch}}<p class=\"mark cash-warning\">Перевірте проводки. Сума за рахунками не підтверджена.</p>{{/cash_mismatch}}";
    let notice = template::render(warning, values)?;
    if !notice.is_empty() {
        let mut normal = values.clone();
        normal.flag("cash_mismatch", false);
        if template::render(custom, &normal)? == html {
            return Ok(notice + &html);
        }
    }
    Ok(html)
}

/// Текст кадрового наказу.
fn fill_order(c: &Connection, id: i64, dir: Option<&Path>) -> Result<(String, bool)> {
    let order = crate::orders::order(c, id)?;
    let people = crate::orders::order_people(c, &order.date)?;
    let mut values = template::Data::default();
    data::order_header(c, &mut values, &order.date)?;
    let day = |date: &str| words::date(date);
    let department = |key: &str| {
        crate::salary::value(key)
            .and_then(|v| crate::salary::title(c, &v))
            .unwrap_or_default()
    };
    let rows = order
        .items
        .iter()
        .map(|i| {
            let mut row = template::Data::default();
            let position = people
                .iter()
                .find(|p| p.employee == i.employee)
                .map_or("", |p| p.position.as_str());
            let position = match order.kind.as_str() {
                // для переведення нові умови названо після дати
                crate::orders::TRANSFER => "",
                _ if i.position.is_empty() => position,
                _ => i.position.as_str(),
            };
            row.set("name", i.name.clone())
                .set("position", position)
                .set(
                    "period",
                    match (order.kind.as_str(), i.till.is_empty()) {
                        (crate::orders::HIRE, _) => format!(
                            "з {}, посадовий оклад {} грн",
                            day(&i.since),
                            i.salary.trim()
                        ),
                        (crate::orders::TRANSFER, _) => {
                            let mut terms = format!("перевести з {}", day(&i.since));
                            if !i.position.is_empty() {
                                terms.push_str(&format!(" на посаду «{}»", i.position));
                            }
                            if !i.department.is_empty() {
                                terms.push_str(&format!(
                                    ", підрозділ «{}»",
                                    department(&i.department)
                                ));
                            }
                            if !i.salary.is_empty() {
                                terms.push_str(&format!(
                                    ", посадовий оклад {} грн",
                                    i.salary.trim()
                                ));
                            }
                            terms
                        }
                        (crate::orders::DISMISS, _) => {
                            format!("останній день роботи {}", day(&i.since))
                        }
                        (_, true) => format!("з {}", day(&i.since)),
                        _ => format!("з {} по {}", day(&i.since), day(&i.till)),
                    },
                );
            row
        })
        .collect();
    let martial = crate::salary::martial(c)?;
    values
        .set("number", order.number.clone())
        .set("date", day(&order.date))
        .set("ground", order.ground.clone())
        .set("basis", order.basis.clone())
        .flag("martial", martial.covers(&order.date))
        .list("rows", rows);
    for kind in [
        crate::orders::UNPAID,
        crate::orders::ANNUAL,
        crate::orders::MILITARY,
        crate::orders::DISMISS,
        crate::orders::HIRE,
        crate::orders::TRANSFER,
    ] {
        values.flag(kind, order.kind == kind);
    }
    let own = match dir {
        Some(dir) => own_template(dir, "hr_order", &order.date)?,
        None => None,
    };
    let template = own
        .as_deref()
        .unwrap_or(include_str!("../../forms/hr_order.html"));
    Ok((template::render(template, &values)?, own.is_some()))
}

/// Ключ правок друку та заповнена форма: документ обліку або кадровий наказ (`hr:N`).
fn source(
    c: &Connection,
    id: &str,
    form: &str,
    dir: Option<&Path>,
) -> Result<(Vec<u8>, String, bool)> {
    links::ensure(c)?;
    if let Some(number) = id.strip_prefix("hr:") {
        let number = number
            .parse()
            .map_err(|_| Error("Наказ не знайдено.".into()))?;
        let (html, own) = fill_order(c, number, dir)?;
        return Ok((
            id.as_bytes().to_vec(),
            crate::logo::add(c, "order", html)?,
            own,
        ));
    }
    if let Some(month) = id.strip_prefix("ts:") {
        let (template, values) = hours::values(c, month, form)?;
        let own = match dir {
            Some(dir) => own_template(dir, &format!("timesheet_{form}"), &format!("{month}-31"))?,
            None => None,
        };
        let html = template::render(own.as_deref().unwrap_or(template), &values)?;
        return Ok((
            id.as_bytes().to_vec(),
            crate::logo::add(c, form, html)?,
            own.is_some(),
        ));
    }
    let key = unhex(id)?;
    let (html, own) = fill(c, &key, form, dir)?;
    Ok((key, crate::logo::add(c, form, html)?, own))
}

// Проведення є технічною межею захисту. Старі чернетки не вилучаємо.
fn cash_locked(c: &Connection, key: &[u8], form: &str) -> Result<bool> {
    let cash = match form {
        "ko1" | "ko2" => true,
        "payroll" => {
            let kind = record::kind_of(c, key)?;
            kind.is_some_and(|(_, name)| name.ends_with("ВКассу"))
        }
        _ => false,
    };
    if !cash {
        return Ok(false);
    }
    Ok(record::object(c, Some(key.to_vec()))?.flag("Posted"))
}

fn check_print_edit(c: &Connection, key: &[u8], form: &str) -> Result<()> {
    if cash_locked(c, key, form)? {
        let message = "Проведений касовий документ доступний лише для читання.";
        return Err(Error(message.into()));
    }
    Ok(())
}

/// Друкована форма документа: виправлена вручну, якщо така збережена.
/// `dir` — тека з бланками користувача.
pub fn print(c: &Connection, id: &str, form: &str, dir: Option<&Path>) -> Result<Printed> {
    let (key, source, own) = source(c, id, form, dir)?;
    let saved: Option<(String, String)> = c
        .query_row(
            "SELECT html, source FROM print_edit WHERE doc = ?1 AND form = ?2",
            (&key, form),
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let locked = cash_locked(c, &key, form)?;
    Ok(print_versions(source, own, saved, locked))
}

fn print_versions(
    source: String,
    own: bool,
    saved: Option<(String, String)>,
    locked: bool,
) -> Printed {
    match saved {
        Some((html, from)) => Printed {
            html,
            own,
            edited: true,
            changed: from != source,
            current: (locked || from != source).then_some(source),
            locked,
        },
        None => Printed {
            html: source,
            own,
            edited: false,
            changed: false,
            current: None,
            locked,
        },
    }
}

/// Зберігає виправлену вручну форму. Дані обліку не міняються.
pub fn save_print(
    c: &Connection,
    id: &str,
    form: &str,
    html: &str,
    dir: Option<&Path>,
) -> Result<()> {
    let (key, source, _) = source(c, id, form, dir)?;
    check_print_edit(c, &key, form)?;
    c.execute(
        "INSERT OR REPLACE INTO print_edit (doc, form, html, source, saved)
         VALUES (?1, ?2, ?3, ?4, datetime('now'))",
        (&key, form, html, source),
    )?;
    Ok(())
}

/// Прибирає ручні правки: форма знову заповнюється з даних.
pub fn reset_print(c: &Connection, id: &str, form: &str) -> Result<()> {
    let key = if id.starts_with("hr:") || id.starts_with("ts:") {
        id.as_bytes().to_vec()
    } else {
        unhex(id)?
    };
    check_print_edit(c, &key, form)?;
    c.execute(
        "DELETE FROM print_edit WHERE doc = ?1 AND form = ?2",
        (key, form),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::template::{render, Data};
    use super::words;

    #[test]
    fn print_comparison_keeps_manual_edits() {
        let saved = Some(("manual".into(), "old".into()));
        let view = super::print_versions("new".into(), true, saved.clone(), false);
        assert!(view.changed && view.edited && view.own);
        assert_eq!(view.html, "manual");
        assert_eq!(view.current.as_deref(), Some("new"));
        let locked = super::print_versions("old".into(), false, saved.clone(), true);
        assert!(locked.locked);
        assert_eq!(locked.current.as_deref(), Some("old"));
        assert_eq!(locked.html, "manual");
        let same = super::print_versions("old".into(), false, saved, false);
        assert_eq!(same.html, "manual");
        assert!(!same.changed && same.current.is_none());
        let fresh = super::print_versions("new".into(), false, None, false);
        assert_eq!(fresh.html, "new");
        assert!(!fresh.edited && fresh.current.is_none());
    }

    #[test]
    fn cash_print_samples() {
        let dir = std::env::var_os("OBLIK_CASH_PDF_DIR").map(std::path::PathBuf::from);
        for form in ["ko1", "ko2"] {
            let layout = super::LAYOUTS.iter().find(|l| l.id == form).unwrap();
            for (mismatch, blank) in [(false, false), (true, false), (false, true)] {
                if blank && form != "ko1" {
                    continue;
                }
                // Вноситель і контрагент різні. Для зведеного ордера поле порожнє.
                let entered = if blank {
                    ""
                } else {
                    "Тестовий учасник"
                };
                let who = super::data::cash_person(form == "ko1", entered.into(), || {
                    Ok("Інший контрагент".to_owned())
                })
                .unwrap();
                assert_eq!(who, entered);
                let mut row = Data::default();
                let amount = if mismatch { "120,04" } else { "120,05" };
                row.set("n", "1").set("account", "361").set("sum", amount);
                let mut data = Data::default();
                data.set("org_name", "Навчальне підприємство")
                    .set("org_code", "00000000")
                    .set("number", "TEST-042")
                    .set("date", "14.12.2026")
                    .set("day", "14.12.2026")
                    .set("person", who)
                    .set("basis", "Перевірка друку на вигаданих даних")
                    .set("total", "120,05")
                    .set("currency", "грн")
                    .set("vat", "0,00")
                    .set("total_words", words::hryvnias(12005))
                    .flag("cash_mismatch", mismatch)
                    .list("accounts", vec![row]);
                let html = render(layout.template, &data).unwrap();
                assert_eq!(html.contains("Перевірте проводки"), mismatch);
                let copies = match (form, blank) {
                    (_, true) => 0,
                    ("ko1", false) => 2,
                    _ => 1,
                };
                assert_eq!(html.matches("Тестовий учасник").count(), copies);
                if let Some(path) = &dir {
                    let name = if blank {
                        "ko1-blank.html".to_owned()
                    } else {
                        format!("{form}-{mismatch}.html")
                    };
                    std::fs::write(path.join(name), html).unwrap();
                }
            }
        }
    }

    #[test]
    fn cash_print_samples_payroll() {
        let dir = std::env::var_os("OBLIK_CASH_PDF_DIR").map(std::path::PathBuf::from);
        let layout = include_str!("../../forms/payroll.html");
        for cash in [true, false] {
            let mut rows = Vec::new();
            for n in 1..=13 {
                let mut row = Data::default();
                row.set("n", n.to_string())
                    .set("staff_number", format!("STAFF{n:02}"))
                    .set("person", format!("Учасник {n}"))
                    .set("tax_code", "TAXTEST")
                    .set("account", "BANKTEST")
                    .set("sum", "10,00");
                rows.push(row);
            }
            let mut data = Data::default();
            data.flag("cash", cash)
                .set("number", "TEST-130")
                .set("total", "130,00")
                .set("count", "13")
                .set("total_words", words::hryvnias(13000))
                .list("cash_pages", super::data::cash_pages(&rows))
                .list("rows", rows);
            let html = render(layout, &data).unwrap();
            assert_eq!(html.contains("TAXTEST"), !cash);
            assert_eq!(html.contains("BANKTEST"), !cash);
            assert_eq!(html.contains("STAFF13"), cash);
            assert_eq!(html.matches("Учасник ").count(), 13);
            if let Some(path) = &dir {
                let name = format!("payroll-{cash}.html");
                std::fs::write(path.join(name), html).unwrap();
            }
        }
    }

    #[test]
    fn custom_cash_without_warning() {
        let mut data = Data::default();
        let render = super::custom_cash;
        assert_eq!(render("order", &data).unwrap(), "order");
        data.flag("cash_mismatch", true);
        let plain = render("order", &data).unwrap();
        assert!(plain.contains("Перевірте проводки"));
        let own = "{{#cash_mismatch}}check{{/cash_mismatch}}";
        assert_eq!(render(own, &data).unwrap(), "check");
    }

    #[test]
    fn amounts_in_words() {
        assert_eq!(words::hryvnias(0), "Нуль гривень 00 копійок");
        assert_eq!(words::hryvnias(101), "Одна гривня 01 копійка");
        assert_eq!(words::hryvnias(222), "Дві гривні 22 копійки");
        assert_eq!(
            words::hryvnias(100_121_110_011),
            "Один мільярд один мільйон двісті одинадцять тисяч сто гривень 11 копійок"
        );
        assert_eq!(words::number(2_002, false), "дві тисячі два");
        assert_eq!(words::date("2026-12-04 10:00:00"), "04 грудня 2026 р.");
        assert_eq!(words::month("2026-12-01"), "Грудень 2026 р.");
    }

    #[test]
    fn template_fills_lists_and_escapes() {
        let mut row = Data::default();
        row.set("name", "<Товар>");
        let mut data = Data::default();
        data.set("title", "A&B")
            .list("rows", vec![row.clone(), row]);
        let out = render(
            "{{title}}:{{#rows}}[{{name}}{{title}}]{{/rows}}{{^no}}-{{/no}}",
            &data,
        );
        assert_eq!(
            out.unwrap(),
            "A&amp;B:[&lt;Товар&gt;A&amp;B][&lt;Товар&gt;A&amp;B]-"
        );
        assert!(render("{{#rows}}", &data).is_err());
    }
}
