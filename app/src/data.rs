//! Команди для даних бази: імпорт з 1С і перегляд.
use crate::{err, safe_file_name, with, Bases, R};
use oblik_core::{
    Analytics, AppSection, Applied, Balance, Card, CardRow, Choice, Document, Filter, Form,
    FormData, Groups, Input, Journal, JournalFilter, Kind, Only, Page, Policy, PolicyChange,
    PolicySection, Printed, Salary, Sheet, TableInfo, Unpaid, Usages,
};
use oblik_core::{Leave, Mark, Order, OrderList, Person, Regime, Timesheet};
use oblik_storage::rusqlite::Connection;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_dialog::DialogExt;

#[derive(Serialize, Clone)]
struct ImportProgress {
    stage: String,
    done: usize,
    total: usize,
    rows: u64,
}

#[derive(Serialize)]
pub struct Imported {
    tables: usize,
    rows: u64,
    entries: u64,
}

#[tauri::command]
pub async fn import_base(
    app: AppHandle,
    s: State<'_, Bases>,
    name: String,
    source_title: String,
    source_filter: String,
    target_title: String,
    filter: String,
) -> R<Option<Imported>> {
    let name = with(&s, |r| r.check_name(&name))?;
    let Some(source) = app
        .dialog()
        .file()
        .set_title(source_title)
        .add_filter(source_filter, &["dt", "1cd", "1CD"])
        .blocking_pick_file()
    else {
        return Ok(None);
    };
    let source: PathBuf = source.into_path().map_err(err)?;
    let Some(target) = app
        .dialog()
        .file()
        .set_title(target_title)
        .set_file_name(format!("{}.oblik", safe_file_name(&name)))
        .add_filter(filter, &["oblik"])
        .blocking_save_file()
    else {
        return Ok(None);
    };
    let target: PathBuf = target.into_path().map_err(err)?;
    let (handle, to) = (app.clone(), target.clone());
    // тривала робота — в окремому потоці, вікно показує поступ
    let summary = tauri::async_runtime::spawn_blocking(move || {
        oblik_import_1c::import(&source, &to, &mut |p| {
            let _ = handle.emit(
                "import",
                ImportProgress {
                    stage: p.stage,
                    done: p.done,
                    total: p.total,
                    rows: p.rows,
                },
            );
        })
    })
    .await
    .map_err(err)?
    .map_err(err)?;
    with(&s, |r| r.add(&name, &target))?;
    Ok(Some(Imported {
        tables: summary.tables,
        rows: summary.rows,
        entries: summary.entries,
    }))
}

/// Запити до баз ідуть по одному: деякі з них уперше будують індекси (пишуть),
/// і паралельний запит отримував би «database is locked».
static DATA: Mutex<()> = Mutex::new(());

/// Виконує запит до бази зі списку, не блокуючи вікно.
async fn query<T: Send + 'static>(
    s: State<'_, Bases>,
    name: String,
    run: impl FnOnce(&Connection) -> oblik_storage::Result<T> + Send + 'static,
) -> R<T> {
    let path = with(&s, |r| Ok(r.get(&name)?.path.clone()))?;
    tauri::async_runtime::spawn_blocking(move || {
        let _turn = DATA.lock().unwrap_or_else(|broken| broken.into_inner());
        run(&oblik_storage::open(&path)?)
    })
    .await
    .map_err(err)?
    .map_err(err)
}

#[tauri::command]
pub async fn data_period(s: State<'_, Bases>, name: String) -> R<Option<(String, String)>> {
    query(s, name, oblik_core::period_of_data).await
}

#[tauri::command]
pub async fn document_counts(
    s: State<'_, Bases>,
    name: String,
    from: String,
) -> R<Vec<(i64, i64)>> {
    query(s, name, move |c| oblik_core::document_counts(c, &from)).await
}

#[tauri::command]
pub async fn ledger_companies(s: State<'_, Bases>, name: String) -> R<Vec<(String, String)>> {
    query(s, name, oblik_core::ledger_companies).await
}

#[tauri::command]
pub async fn balance(
    s: State<'_, Bases>,
    name: String,
    from: String,
    to: String,
    company: String,
) -> R<Balance> {
    query(s, name, move |c| {
        oblik_core::trial_balance_for(c, &from, &to, &company)
    })
    .await
}

#[tauri::command]
pub async fn journal(
    s: State<'_, Bases>,
    name: String,
    from: String,
    to: String,
    filter: JournalFilter,
    page: usize,
) -> R<Journal> {
    query(s, name, move |c| {
        oblik_core::journal(c, &from, &to, &filter, page)
    })
    .await
}

/// Кореспонденція рахунків за відбором журналу.
#[tauri::command]
pub async fn journal_correspondence(
    s: State<'_, Bases>,
    name: String,
    from: String,
    to: String,
    filter: JournalFilter,
) -> R<Vec<oblik_core::Correspondence>> {
    query(s, name, move |c| {
        oblik_core::journal_correspondence(c, &from, &to, &filter)
    })
    .await
}

/// Зведення проводок за відбором: за рахунками, місяцями, видами документів, документами.
#[tauri::command]
pub async fn journal_groups(
    s: State<'_, Bases>,
    name: String,
    from: String,
    to: String,
    filter: JournalFilter,
    by: String,
) -> R<Vec<oblik_core::JournalGroup>> {
    query(s, name, move |c| {
        oblik_core::journal_groups(c, &from, &to, &filter, &by)
    })
    .await
}

/// Скільки в періоді підозрілих проводок за кожною перевіркою.
#[tauri::command]
pub async fn journal_problems(
    s: State<'_, Bases>,
    name: String,
    from: String,
    to: String,
) -> R<Vec<(String, usize)>> {
    query(s, name, move |c| {
        oblik_core::journal_problems(c, &from, &to)
    })
    .await
}

/// Зберігає проводки відбору в таблицю CSV; `false` — вибір файла скасовано.
#[tauri::command]
#[allow(clippy::too_many_arguments)] // аргументи команди Tauri — це поля запиту вікна
pub async fn journal_export(
    app: AppHandle,
    s: State<'_, Bases>,
    name: String,
    from: String,
    to: String,
    filter: JournalFilter,
    title: String,
    file: String,
) -> R<bool> {
    let Some(target) = app
        .dialog()
        .file()
        .set_title(title)
        .set_file_name(format!("{}.csv", safe_file_name(&file)))
        .add_filter("CSV", &["csv"])
        .blocking_save_file()
    else {
        return Ok(false);
    };
    let target: PathBuf = target.into_path().map_err(err)?;
    let text = query(s, name, move |c| {
        oblik_core::journal_csv(c, &from, &to, &filter)
    })
    .await?;
    std::fs::write(target, text).map_err(err)?;
    Ok(true)
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn card(
    s: State<'_, Bases>,
    name: String,
    account: String,
    from: String,
    to: String,
    only: Option<Only>,
    page: usize,
    company: String,
) -> R<Card> {
    query(s, name, move |c| {
        oblik_core::account_card_for(c, &account, &from, &to, only.as_ref(), page, &company)
    })
    .await
}

#[tauri::command]
pub async fn analytics_kinds(
    s: State<'_, Bases>,
    name: String,
    account: String,
    company: String,
) -> R<Vec<Kind>> {
    query(s, name, move |c| {
        oblik_core::analytics_kinds_for(c, &account, &company)
    })
    .await
}

#[tauri::command]
pub async fn analytics(
    s: State<'_, Bases>,
    name: String,
    account: String,
    kind: String,
    from: String,
    to: String,
    company: String,
) -> R<Analytics> {
    query(s, name, move |c| {
        oblik_core::analytics_for(c, &account, &kind, &from, &to, &company)
    })
    .await
}

#[tauri::command]
pub async fn document(s: State<'_, Bases>, name: String, id: String) -> R<Document> {
    query(s, name, move |c| oblik_core::document(c, &id)).await
}

/// Заповнений бланк. Власні бланки беруться з теки `forms` поруч із файлом бази.
#[tauri::command]
pub async fn print_form(s: State<'_, Bases>, name: String, id: String, form: String) -> R<Printed> {
    let path = with(&s, |r| Ok(r.get(&name)?.path.clone()))?;
    let dir = PathBuf::from(&path).parent().map(|p| p.join("forms"));
    query(s, name, move |c| {
        oblik_core::print(c, &id, &form, dir.as_deref())
    })
    .await
}

#[tauri::command]
pub async fn print_save(
    s: State<'_, Bases>,
    name: String,
    id: String,
    form: String,
    html: String,
) -> R<()> {
    let path = with(&s, |r| Ok(r.get(&name)?.path.clone()))?;
    let dir = PathBuf::from(&path).parent().map(|p| p.join("forms"));
    query(s, name, move |c| {
        oblik_core::save_print(c, &id, &form, &html, dir.as_deref())
    })
    .await
}

#[tauri::command]
pub async fn print_reset(s: State<'_, Bases>, name: String, id: String, form: String) -> R<()> {
    query(s, name, move |c| oblik_core::reset_print(c, &id, &form)).await
}

#[tauri::command]
pub async fn report_presets(
    s: State<'_, Bases>,
    name: String,
    change: Option<oblik_core::PresetChange>,
) -> R<Vec<(String, String)>> {
    query(s, name, move |c| oblik_core::report_presets(c, change)).await
}

#[tauri::command]
pub async fn report_archive(s: State<'_, Bases>, name: String) -> R<Vec<oblik_core::ArchiveItem>> {
    query(s, name, oblik_core::report_archive).await
}

#[tauri::command]
pub async fn archive_save(
    s: State<'_, Bases>,
    name: String,
    title: String,
    params: String,
    rows: Vec<Vec<String>>,
) -> R<i64> {
    query(s, name, move |c| {
        oblik_core::archive_save(c, &title, &params, &rows)
    })
    .await
}

#[tauri::command]
pub async fn archive_register(
    s: State<'_, Bases>,
    name: String,
    table: i64,
    filter: Filter,
    title: String,
    params: String,
) -> R<i64> {
    query(s, name, move |c| {
        oblik_core::archive_register(c, table, &filter, &title, &params)
    })
    .await
}

#[tauri::command]
pub async fn archive_rows(
    s: State<'_, Bases>,
    name: String,
    id: i64,
) -> R<oblik_core::ArchiveCopy> {
    query(s, name, move |c| oblik_core::archive_rows(c, id)).await
}

#[tauri::command]
pub async fn archive_remove(s: State<'_, Bases>, name: String, id: i64) -> R<()> {
    query(s, name, move |c| oblik_core::archive_remove(c, id)).await
}

#[tauri::command]
pub async fn register_slice(
    s: State<'_, Bases>,
    name: String,
    table: i64,
    date: String,
) -> R<oblik_core::Slice> {
    query(s, name, move |c| {
        oblik_core::register_slice(c, table, &date)
    })
    .await
}

#[tauri::command]
pub async fn account_balance(
    s: State<'_, Bases>,
    name: String,
    accounts: Vec<String>,
    from: String,
    to: String,
) -> R<oblik_core::AccountBalance> {
    query(s, name, move |c| {
        oblik_core::account_balance(c, &accounts, &from, &to)
    })
    .await
}

#[tauri::command]
pub async fn account_turnovers(
    s: State<'_, Bases>,
    name: String,
    accounts: Vec<String>,
    from: String,
    to: String,
    kind: Option<String>,
) -> R<Vec<oblik_core::Turnover>> {
    query(s, name, move |c| {
        oblik_core::account_turnovers(c, &accounts, &from, &to, kind.as_deref())
    })
    .await
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn export_workbook(
    app: AppHandle,
    s: State<'_, Bases>,
    name: String,
    month: String,
    title: String,
    esv: bool,
    people: Option<String>,
    overhead: Option<bool>,
    report: Option<Vec<Vec<String>>>,
    register: Option<(i64, Filter)>,
) -> R<bool> {
    let file = if people.as_deref() == Some("pit") {
        "ПДФО_особи"
    } else if people.is_some() {
        "ЄСВ_особи"
    } else if register.is_some() {
        "Register"
    } else if report.is_some() {
        "Report"
    } else if overhead.is_some() {
        "Звірка"
    } else if esv {
        "ЄСВ"
    } else {
        "Табель"
    };
    let suggested = safe_file_name(&format!("{file}_{month}"));
    let Some(target) = app
        .dialog()
        .file()
        .set_title(title)
        .set_file_name(format!("{suggested}.xlsx"))
        .add_filter("Excel", &["xlsx"])
        .blocking_save_file()
    else {
        return Ok(false);
    };
    let path = target.into_path().map_err(err)?;
    if !path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("xlsx"))
    {
        return Err("Потрібне розширення .xlsx".into());
    }
    let bytes = query(s, name, move |c| {
        if let Some(kind) = people {
            if kind == "pit" {
                oblik_core::pit_people_xlsx(c, &month)
            } else {
                oblik_core::esv_people_xlsx(c, &month)
            }
        } else if let Some((id, filter)) = register {
            oblik_core::register_xlsx(c, id, &filter)
        } else if let Some(rows) = report {
            oblik_core::turnover_xlsx(&rows)
        } else if let Some(include) = overhead {
            oblik_core::closing_xlsx(c, &month, include)
        } else if esv {
            oblik_core::esv_xlsx(c, &month)
        } else {
            oblik_core::time_xlsx(c, &month)
        }
    })
    .await?;
    std::fs::write(path, bytes).map_err(err)?;
    Ok(true)
}

#[tauri::command]
pub async fn esv_review(
    s: State<'_, Bases>,
    name: String,
    month: String,
) -> R<Vec<oblik_core::EsvReview>> {
    query(s, name, move |c| oblik_core::esv_review(c, &month)).await
}

#[tauri::command]
pub async fn esv_people(
    s: State<'_, Bases>,
    name: String,
    month: String,
) -> R<oblik_core::EsvPeople> {
    query(s, name, move |c| oblik_core::esv_people(c, &month)).await
}

#[tauri::command]
pub async fn stock(
    s: State<'_, Bases>,
    name: String,
    from: String,
    to: String,
) -> R<oblik_core::Stock> {
    query(s, name, move |c| oblik_core::stock(c, &from, &to)).await
}

#[tauri::command]
pub async fn stock_xlsx(
    app: AppHandle,
    s: State<'_, Bases>,
    name: String,
    from: String,
    to: String,
    title: String,
) -> R<bool> {
    let suggested = safe_file_name(&format!("Запаси_{from}_{to}"));
    let Some(target) = app
        .dialog()
        .file()
        .set_title(title)
        .set_file_name(format!("{suggested}.xlsx"))
        .add_filter("Excel", &["xlsx"])
        .blocking_save_file()
    else {
        return Ok(false);
    };
    let path = target.into_path().map_err(err)?;
    if !path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("xlsx"))
    {
        return Err("Потрібне розширення .xlsx".into());
    }
    let bytes = query(s, name, move |c| oblik_core::stock_xlsx(c, &from, &to)).await?;
    std::fs::write(path, bytes).map_err(err)?;
    Ok(true)
}

#[tauri::command]
pub async fn reconcile_parties(
    s: State<'_, Bases>,
    name: String,
) -> R<Vec<oblik_core::ReconcileParty>> {
    query(s, name, oblik_core::reconcile_parties).await
}

#[tauri::command]
pub async fn reconcile(
    s: State<'_, Bases>,
    name: String,
    party: String,
    from: String,
    to: String,
) -> R<oblik_core::Reconciliation> {
    query(s, name, move |c| {
        oblik_core::reconcile(c, &party, &from, &to)
    })
    .await
}

#[tauri::command]
pub async fn reconcile_form(
    s: State<'_, Bases>,
    name: String,
    party: String,
    from: String,
    to: String,
) -> R<String> {
    query(s, name, move |c| {
        oblik_core::reconcile_form(c, &party, &from, &to)
    })
    .await
}

#[tauri::command]
pub async fn reconcile_xlsx(
    app: AppHandle,
    s: State<'_, Bases>,
    name: String,
    party: String,
    from: String,
    to: String,
    title: String,
) -> R<bool> {
    let suggested = safe_file_name(&format!("Акт_звірки_{from}_{to}"));
    let Some(target) = app
        .dialog()
        .file()
        .set_title(title)
        .set_file_name(format!("{suggested}.xlsx"))
        .add_filter("Excel", &["xlsx"])
        .blocking_save_file()
    else {
        return Ok(false);
    };
    let path = target.into_path().map_err(err)?;
    if !path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("xlsx"))
    {
        return Err("Потрібне розширення .xlsx".into());
    }
    let bytes = query(s, name, move |c| {
        oblik_core::reconcile_xlsx(c, &party, &from, &to)
    })
    .await?;
    std::fs::write(path, bytes).map_err(err)?;
    Ok(true)
}

#[tauri::command]
pub async fn pit_people(
    s: State<'_, Bases>,
    name: String,
    month: String,
) -> R<oblik_core::PitPeople> {
    query(s, name, move |c| oblik_core::pit_people(c, &month)).await
}

#[tauri::command]
pub async fn esv_xml(
    app: AppHandle,
    s: State<'_, Bases>,
    name: String,
    month: String,
    header: String,
    title: String,
    pit: bool,
) -> R<Vec<String>> {
    let Some(folder) = app.dialog().file().set_title(title).blocking_pick_folder() else {
        return Ok(Vec::new());
    };
    let dir = folder.into_path().map_err(err)?;
    let files = query(s, name, move |c| {
        oblik_core::esv_xml(c, &month, &header, pit)
    })
    .await?;
    let mut saved = Vec::new();
    for file in files {
        std::fs::write(dir.join(&file.name), &file.bytes).map_err(err)?;
        saved.push(file.name);
    }
    Ok(saved)
}

#[tauri::command]
pub async fn closing_review(
    s: State<'_, Bases>,
    name: String,
    month: String,
    overhead: bool,
) -> R<Vec<oblik_core::ClosingRow>> {
    query(s, name, move |c| {
        oblik_core::closing_review(c, &month, overhead)
    })
    .await
}

#[tauri::command]
pub async fn check_orders(
    s: State<'_, Bases>,
    name: String,
    year: String,
) -> R<Vec<oblik_core::OrderCheck>> {
    query(s, name, move |c| oblik_core::check_orders(c, &year)).await
}

#[tauri::command]
pub async fn cash_organizations(s: State<'_, Bases>, name: String) -> R<Vec<(String, String)>> {
    query(s, name, oblik_core::cash_organizations).await
}

#[tauri::command]
pub async fn cash_currencies(s: State<'_, Bases>, name: String) -> R<Vec<(String, String)>> {
    query(s, name, oblik_core::cash_currencies).await
}

#[tauri::command]
pub async fn cash_forms(
    s: State<'_, Bases>,
    name: String,
    from: String,
    to: String,
    options: oblik_core::CashOptions,
) -> R<oblik_core::CashForms> {
    query(s, name, move |c| {
        oblik_core::cash_report(c, &from, &to, &options)
    })
    .await
}

/// Системний друк вікна; звідти ж можна зберегти у PDF.
#[tauri::command]
pub fn print_window(window: tauri::WebviewWindow) -> R<()> {
    window.print().map_err(crate::err)
}

#[tauri::command]
pub async fn usages(s: State<'_, Bases>, name: String, id: String) -> R<Usages> {
    query(s, name, move |c| oblik_core::usages(c, &id)).await
}

#[tauri::command]
pub async fn usage_rows(
    s: State<'_, Bases>,
    name: String,
    id: String,
    table: i64,
    pos: i64,
    page: usize,
) -> R<Page> {
    query(s, name, move |c| {
        oblik_core::usage_rows(c, &id, table, pos, page)
    })
    .await
}

#[tauri::command]
pub async fn usage_entries(s: State<'_, Bases>, name: String, id: String, page: usize) -> R<Card> {
    query(s, name, move |c| oblik_core::usage_entries(c, &id, page)).await
}

#[tauri::command]
pub async fn tables(s: State<'_, Bases>, name: String) -> R<Vec<TableInfo>> {
    query(s, name, oblik_core::tables).await
}

#[tauri::command]
pub async fn rows(
    s: State<'_, Bases>,
    name: String,
    table: i64,
    filter: Filter,
    page: usize,
) -> R<Page> {
    query(s, name, move |c| {
        oblik_core::table_rows(c, table, &filter, page)
    })
    .await
}

#[tauri::command]
pub async fn groups(
    s: State<'_, Bases>,
    name: String,
    table: i64,
    by: i64,
    filter: Filter,
) -> R<Groups> {
    query(s, name, move |c| {
        oblik_core::table_groups(c, table, by, &filter)
    })
    .await
}

#[tauri::command]
pub async fn sections(s: State<'_, Bases>, name: String) -> R<Vec<AppSection>> {
    query(s, name, oblik_core::sections).await
}

#[tauri::command]
pub async fn forms(s: State<'_, Bases>, name: String) -> R<Vec<Form>> {
    query(s, name, oblik_core::forms).await
}

#[tauri::command]
pub async fn form_data(s: State<'_, Bases>, name: String, form: String) -> R<FormData> {
    query(s, name, move |c| oblik_core::form_data(c, &form)).await
}

/// Завантажує накази з вибраної таблиці; `None` — вибір скасовано.
#[tauri::command]
pub async fn orders_load(
    app: AppHandle,
    s: State<'_, Bases>,
    name: String,
    title: String,
    filter: String,
) -> R<Option<oblik_core::Loaded>> {
    let Some(file) = app
        .dialog()
        .file()
        .set_title(title)
        .add_filter(filter, &["csv", "txt"])
        .blocking_pick_file()
    else {
        return Ok(None);
    };
    let path: std::path::PathBuf = file.into_path().map_err(|e| e.to_string())?;
    let table = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    query(s, name, move |c| oblik_core::orders_load(c, &table))
        .await
        .map(Some)
}

/// Вибір файла витягу з Реєстру військовозобов’язаних; `None` — вибір скасовано.
#[tauri::command]
pub async fn military_pick(app: AppHandle, title: String, filter: String) -> R<Option<String>> {
    let Some(file) = app
        .dialog()
        .file()
        .set_title(title)
        .add_filter(filter, &["xlsx"])
        .blocking_pick_file()
    else {
        return Ok(None);
    };
    let path: PathBuf = file.into_path().map_err(|e| e.to_string())?;
    Ok(Some(path.to_string_lossy().into_owned()))
}

fn military_file(path: &str) -> R<(String, Vec<u8>)> {
    let path = PathBuf::from(path);
    let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    Ok((name, bytes))
}

#[tauri::command]
pub async fn military_preview(
    s: State<'_, Bases>,
    name: String,
    path: String,
) -> R<oblik_core::MilitaryPreview> {
    let (_, bytes) = military_file(&path)?;
    query(s, name, move |c| oblik_core::military_preview(c, &bytes)).await
}

#[tauri::command]
pub async fn military_import(
    s: State<'_, Bases>,
    name: String,
    path: String,
    mode: String,
) -> R<oblik_core::MilitaryApplied> {
    let (file, bytes) = military_file(&path)?;
    query(s, name, move |c| {
        oblik_core::military_import(c, &file, &bytes, &mode)
    })
    .await
}

#[tauri::command]
pub async fn military_imports(
    s: State<'_, Bases>,
    name: String,
) -> R<Vec<oblik_core::MilitaryImport>> {
    query(s, name, oblik_core::military_imports).await
}

#[tauri::command]
pub async fn military_profiles(
    s: State<'_, Bases>,
    name: String,
) -> R<Vec<oblik_core::MilitaryProfile>> {
    query(s, name, oblik_core::military_profiles).await
}

#[tauri::command]
pub async fn values(
    s: State<'_, Bases>,
    name: String,
    kind: String,
    search: String,
    owner: String,
) -> R<Vec<Choice>> {
    query(s, name, move |c| {
        oblik_core::values(c, &kind, &search, &owner)
    })
    .await
}

#[tauri::command]
pub async fn blank(s: State<'_, Bases>, name: String, form: String, operation: String) -> R<Input> {
    query(s, name, move |c| oblik_core::blank(c, &form, &operation)).await
}

#[tauri::command]
pub async fn draft(s: State<'_, Bases>, name: String, id: String) -> R<Input> {
    query(s, name, move |c| oblik_core::draft(c, &id)).await
}

#[tauri::command]
pub async fn own(s: State<'_, Bases>, name: String, id: String) -> R<Option<Input>> {
    query(s, name, move |c| oblik_core::own(c, &id)).await
}

/// Заповнює (`fill`) або перераховує нарахування зарплати; у базу нічого не пише.
#[tauri::command]
pub async fn salary_count(
    s: State<'_, Bases>,
    name: String,
    input: Input,
    fill: bool,
) -> R<Salary> {
    query(s, name, move |c| oblik_core::salary_count(c, &input, fill)).await
}

/// Заповнює (`fill`) або перераховує відомість на виплату; у базу нічого не пише.
#[tauri::command]
pub async fn sheet_count(s: State<'_, Bases>, name: String, input: Input, fill: bool) -> R<Sheet> {
    query(s, name, move |c| oblik_core::sheet_count(c, &input, fill)).await
}

#[tauri::command]
pub async fn unpaid_sheets(s: State<'_, Bases>, name: String, input: Input) -> R<Vec<Unpaid>> {
    query(s, name, move |c| oblik_core::unpaid_sheets(c, &input)).await
}

#[tauri::command]
pub async fn preview(s: State<'_, Bases>, name: String, input: Input) -> R<Vec<CardRow>> {
    query(s, name, move |c| {
        let instead = input.id.clone();
        oblik_core::preview(c, &input, &instead)
    })
    .await
}

#[tauri::command]
pub async fn save_document(
    s: State<'_, Bases>,
    name: String,
    input: Input,
    confirmed: String,
) -> R<(String, String)> {
    query(s, name, move |c| {
        oblik_core::save_checked(c, &input, &confirmed)
    })
    .await
}

#[tauri::command]
pub async fn generic_specs(s: State<'_, Bases>, name: String) -> R<Vec<oblik_core::DocSpec>> {
    query(s, name, oblik_core::doc_specs).await
}

#[tauri::command]
pub async fn generic_list(
    s: State<'_, Bases>,
    name: String,
    kind: String,
) -> R<Vec<oblik_core::DraftInfo>> {
    query(s, name, move |c| oblik_core::list_drafts(c, &kind)).await
}

#[tauri::command]
pub async fn generic_load(
    s: State<'_, Bases>,
    name: String,
    id: String,
) -> R<Option<oblik_core::Draft>> {
    query(s, name, move |c| oblik_core::load_draft(c, &id)).await
}

#[tauri::command]
pub async fn generic_save(
    s: State<'_, Bases>,
    name: String,
    kind: String,
    entry: oblik_core::Entry,
    id: String,
) -> R<String> {
    query(s, name, move |c| {
        let spec = oblik_core::doc_spec(c, &kind)?
            .ok_or_else(|| oblik_storage::Error("Невідомий вид документа.".into()))?;
        oblik_core::save_draft(c, &spec, &entry, &id)
    })
    .await
}

#[tauri::command]
pub async fn generic_delete(s: State<'_, Bases>, name: String, id: String) -> R<bool> {
    query(s, name, move |c| oblik_core::delete_draft(c, &id)).await
}

#[tauri::command]
pub async fn lock(s: State<'_, Bases>, name: String) -> R<String> {
    query(s, name, oblik_core::lock).await
}

#[tauri::command]
pub async fn set_lock(s: State<'_, Bases>, name: String, date: String) -> R<()> {
    query(s, name, move |c| oblik_core::set_lock(c, &date)).await
}

#[tauri::command]
pub async fn delete_document(s: State<'_, Bases>, name: String, id: String) -> R<()> {
    query(s, name, move |c| oblik_core::delete(c, &id)).await
}

#[tauri::command]
pub async fn policy_sections(s: State<'_, Bases>, name: String) -> R<Vec<PolicySection>> {
    query(s, name, oblik_core::policy_sections).await
}

#[tauri::command]
pub async fn policy(
    s: State<'_, Bases>,
    name: String,
    section: String,
    series: String,
) -> R<Policy> {
    query(s, name, move |c| oblik_core::policy(c, &section, &series)).await
}

#[tauri::command]
pub async fn policy_save(s: State<'_, Bases>, name: String, change: PolicyChange) -> R<()> {
    query(s, name, move |c| oblik_core::policy_save(c, &change)).await
}

#[tauri::command]
pub async fn policy_delete(
    s: State<'_, Bases>,
    name: String,
    section: String,
    series: String,
    since: String,
) -> R<()> {
    query(s, name, move |c| {
        oblik_core::policy_delete(c, &section, &series, &since)
    })
    .await
}

#[tauri::command]
pub async fn policy_applied(s: State<'_, Bases>, name: String, date: String) -> R<Vec<Applied>> {
    query(s, name, move |c| oblik_core::policy_applied(c, &date)).await
}

#[tauri::command]
pub async fn timesheet(s: State<'_, Bases>, name: String, month: String) -> R<Timesheet> {
    query(s, name, move |c| oblik_core::timesheet(c, &month)).await
}

#[tauri::command]
pub async fn timesheet_mark(s: State<'_, Bases>, name: String, mark: Mark) -> R<()> {
    query(s, name, move |c| oblik_core::timesheet_mark(c, &mark)).await
}

#[tauri::command]
pub async fn timesheet_fill(
    s: State<'_, Bases>,
    name: String,
    month: String,
    employee: String,
) -> R<usize> {
    query(s, name, move |c| {
        oblik_core::timesheet_fill(c, &month, &employee)
    })
    .await
}

#[tauri::command]
pub async fn regimes(s: State<'_, Bases>, name: String, employee: String) -> R<Vec<Regime>> {
    query(s, name, move |c| oblik_core::regimes(c, &employee)).await
}

#[tauri::command]
pub async fn regime_save(
    s: State<'_, Bases>,
    name: String,
    employee: String,
    was: String,
    regime: Regime,
) -> R<()> {
    query(s, name, move |c| {
        oblik_core::regime_save(c, &employee, &was, &regime)
    })
    .await
}

#[tauri::command]
pub async fn regime_delete(
    s: State<'_, Bases>,
    name: String,
    employee: String,
    since: String,
) -> R<()> {
    query(s, name, move |c| {
        oblik_core::regime_delete(c, &employee, &since)
    })
    .await
}

#[tauri::command]
pub async fn leaves(s: State<'_, Bases>, name: String, employee: String) -> R<Vec<Leave>> {
    query(s, name, move |c| oblik_core::leaves(c, &employee)).await
}

#[tauri::command]
pub async fn leave_save(
    s: State<'_, Bases>,
    name: String,
    employee: String,
    was: String,
    leave: Leave,
) -> R<()> {
    query(s, name, move |c| {
        oblik_core::leave_save(c, &employee, &was, &leave)
    })
    .await
}

#[tauri::command]
pub async fn leave_delete(
    s: State<'_, Bases>,
    name: String,
    employee: String,
    since: String,
) -> R<()> {
    query(s, name, move |c| {
        oblik_core::leave_delete(c, &employee, &since)
    })
    .await
}

#[tauri::command]
pub async fn orders(s: State<'_, Bases>, name: String, year: String) -> R<OrderList> {
    query(s, name, move |c| oblik_core::orders(c, &year)).await
}

#[tauri::command]
pub async fn order(s: State<'_, Bases>, name: String, id: i64) -> R<Order> {
    query(s, name, move |c| oblik_core::order(c, id)).await
}

#[tauri::command]
pub async fn order_people(s: State<'_, Bases>, name: String, date: String) -> R<Vec<Person>> {
    query(s, name, move |c| oblik_core::order_people(c, &date)).await
}

#[tauri::command]
pub async fn order_number(s: State<'_, Bases>, name: String, date: String) -> R<String> {
    query(s, name, move |c| oblik_core::order_number(c, &date)).await
}

#[tauri::command]
pub async fn order_save(s: State<'_, Bases>, name: String, order: Order) -> R<i64> {
    query(s, name, move |c| oblik_core::order_save(c, &order)).await
}

#[tauri::command]
pub async fn order_delete(s: State<'_, Bases>, name: String, id: i64) -> R<()> {
    query(s, name, move |c| oblik_core::order_delete(c, id)).await
}

#[tauri::command]
pub async fn order_renew(s: State<'_, Bases>, name: String, month: String) -> R<Order> {
    query(s, name, move |c| oblik_core::order_renew(c, &month)).await
}

#[tauri::command]
pub async fn logo(s: State<'_, Bases>, name: String) -> R<String> {
    query(s, name, oblik_core::logo).await
}

#[tauri::command]
pub async fn logo_set(s: State<'_, Bases>, name: String, data: String) -> R<()> {
    query(s, name, move |c| oblik_core::logo_set(c, &data)).await
}

#[tauri::command]
pub async fn order_choices(s: State<'_, Bases>, name: String) -> R<oblik_core::OrderChoices> {
    query(s, name, oblik_core::order_choices).await
}
