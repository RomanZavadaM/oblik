// у релізі під Windows не показувати консоль
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod data;

use oblik_storage::{Entry, Registry};
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{AppHandle, Manager, State, WebviewWindowBuilder};
use tauri_plugin_dialog::DialogExt;

/// Список баз або причина, чому його не вдалося прочитати (тоді вікно її покаже).
struct Bases(Mutex<oblik_storage::Result<Registry>>);
type R<T> = Result<T, String>;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn with<T>(s: &State<Bases>, f: impl FnOnce(&mut Registry) -> oblik_storage::Result<T>) -> R<T> {
    let mut guard = s.0.lock().map_err(err)?;
    match &mut *guard {
        Ok(registry) => f(registry).map_err(err),
        Err(e) => Err(err(e)),
    }
}

#[tauri::command]
fn list(s: State<Bases>) -> R<Vec<Entry>> {
    with(&s, |r| Ok(r.entries().to_vec()))
}

// Команди з діалогами асинхронні, щоб не блокувати головний потік.
#[tauri::command]
async fn create_base(
    app: AppHandle,
    s: State<'_, Bases>,
    name: String,
    title: String,
    filter: String,
) -> R<bool> {
    let name = with(&s, |r| r.check_name(&name))?;
    let Some(file) = app
        .dialog()
        .file()
        .set_title(title)
        .set_file_name(format!("{}.oblik", safe_file_name(&name)))
        .add_filter(filter, &["oblik"])
        .blocking_save_file()
    else {
        return Ok(false);
    };
    let path: PathBuf = file.into_path().map_err(err)?;
    oblik_storage::create(&path).map_err(err)?;
    with(&s, |r| r.add(&name, &path))?;
    Ok(true)
}

#[tauri::command]
async fn add_existing(
    app: AppHandle,
    s: State<'_, Bases>,
    name: String,
    title: String,
    filter: String,
) -> R<bool> {
    let name = with(&s, |r| r.check_name(&name))?;
    let Some(file) = app
        .dialog()
        .file()
        .set_title(title)
        .add_filter(filter, &["oblik"])
        .blocking_pick_file()
    else {
        return Ok(false);
    };
    let path: PathBuf = file.into_path().map_err(err)?;
    oblik_storage::verify(&path).map_err(err)?;
    with(&s, |r| r.add(&name, &path))?;
    Ok(true)
}

#[tauri::command]
fn rename_base(s: State<Bases>, old: String, new: String) -> R<()> {
    with(&s, |r| r.rename(&old, &new))
}

#[tauri::command]
fn remove_base(s: State<Bases>, name: String) -> R<()> {
    with(&s, |r| r.remove(&name))
}

#[tauri::command]
fn open_base(s: State<Bases>, name: String) -> R<()> {
    let path = with(&s, |r| Ok(r.get(&name)?.path.clone()))?;
    oblik_storage::verify(&path).map_err(err)
}

#[tauri::command]
async fn backup_base(
    app: AppHandle,
    s: State<'_, Bases>,
    name: String,
    title: String,
    file: String,
) -> R<bool> {
    let source = with(&s, |r| Ok(r.get(&name)?.path.clone()))?;
    let Some(file) = app
        .dialog()
        .file()
        .set_title(title)
        .set_file_name(format!("{}.oblik", safe_file_name(&file)))
        .blocking_save_file()
    else {
        return Ok(false);
    };
    oblik_storage::backup(&source, &file.into_path().map_err(err)?).map_err(err)?;
    Ok(true)
}

/// Переносить власні дані з вибраного файлу бази в базу `name`.
#[tauri::command]
async fn transfer_own(
    app: AppHandle,
    s: State<'_, Bases>,
    name: String,
    title: String,
    filter: String,
) -> R<Option<oblik_core::Transfer>> {
    let target = with(&s, |r| Ok(r.get(&name)?.path.clone()))?;
    let Some(source) = app
        .dialog()
        .file()
        .set_title(title)
        .add_filter(filter, &["oblik"])
        .blocking_pick_file()
    else {
        return Ok(None);
    };
    let source: PathBuf = source.into_path().map_err(err)?;
    tauri::async_runtime::spawn_blocking(move || oblik_core::transfer(&source, &target))
        .await
        .map_err(err)?
        .map(Some)
        .map_err(err)
}

/// Копія файла 1С до запису та (документ, що з ним сталося).
type Written = (String, Vec<(String, String)>, usize);

#[tauri::command]
async fn one_c_choices(s: State<'_, Bases>, name: String) -> R<Vec<(String, String)>> {
    let base = with(&s, |r| Ok(r.get(&name)?.path.clone()))?;
    tauri::async_runtime::spawn_blocking(move || oblik_import_1c::cd::export_choices(&base))
        .await
        .map_err(err)?
        .map_err(err)
}

/// Записує й проводить введені документи в копії бази 1С або скасовує проведення.
#[tauri::command]
async fn to_1c(
    app: AppHandle,
    s: State<'_, Bases>,
    name: String,
    title: String,
    filter: String,
    undo: bool,
    ids: Vec<String>,
) -> R<Option<Written>> {
    let base = with(&s, |r| Ok(r.get(&name)?.path.clone()))?;
    let Some(file) = app
        .dialog()
        .file()
        .set_title(title)
        .add_filter(filter, &["1CD", "1cd"])
        .blocking_pick_file()
    else {
        return Ok(None);
    };
    let file: PathBuf = file.into_path().map_err(err)?;
    tauri::async_runtime::spawn_blocking(move || {
        oblik_import_1c::cd::apply_selected(&file, &base, undo, &ids)
    })
    .await
    .map_err(err)?
    .map(|done| Some((done.backup, done.lines, done.completed)))
    .map_err(err)
}

fn safe_file_name(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_alphanumeric() || " _-".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect()
}

fn version() -> String {
    let number = env!("CARGO_PKG_VERSION");
    // у стабільному випуску номера тестової збірки немає
    match option_env!("OBLIK_BUILD").filter(|build| !build.is_empty()) {
        Some(build) => build.to_string(),
        None => number.to_string(),
    }
}

/// Заголовок вікна вибраною мовою; номер збірки лишається видимим.
#[tauri::command]
fn set_title(window: tauri::WebviewWindow, title: String) -> R<()> {
    window
        .set_title(&format!("{title} — {}", version()))
        .map_err(err)
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let program = std::env::current_exe()?;
            // портативна версія тримає все своє поряд із програмою
            let portable = oblik_storage::portable_dir(program.parent());
            let settings = match portable {
                Some(dir) => dir.to_path_buf(),
                None => app.path().app_config_dir()?,
            };
            app.manage(Bases(Mutex::new(Registry::load(
                settings.join("bases.json"),
            ))));
            let mut window =
                WebviewWindowBuilder::from_config(app.handle(), &app.config().app.windows[0])?;
            if let Some(dir) = portable {
                window = window.data_directory(dir.join("webview"));
            }
            // номер версії в заголовку, щоб під час тестування було видно, яка збірка
            let title = format!("{} — {}", app.config().app.windows[0].title, version());
            window.title(title).build()?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            list,
            create_base,
            add_existing,
            rename_base,
            remove_base,
            open_base,
            set_title,
            backup_base,
            transfer_own,
            one_c_choices,
            to_1c,
            data::export_workbook,
            data::esv_review,
            data::esv_people,
            data::reconcile_parties,
            data::reconcile,
            data::reconcile_xlsx,
            data::reconcile_form,
            data::stock,
            data::stock_xlsx,
            data::esv_xml,
            data::pit_people,
            data::closing_review,
            data::check_orders,
            data::cash_organizations,
            data::cash_currencies,
            data::cash_forms,
            data::import_base,
            data::data_period,
            data::document_counts,
            data::ledger_companies,
            data::balance,
            data::card,
            data::account_balance,
            data::account_turnovers,
            data::report_presets,
            data::report_archive,
            data::register_slice,
            data::archive_save,
            data::archive_register,
            data::archive_rows,
            data::archive_remove,
            data::journal,
            data::journal_export,
            data::journal_correspondence,
            data::journal_groups,
            data::journal_problems,
            data::analytics_kinds,
            data::analytics,
            data::document,
            data::usages,
            data::print_form,
            data::print_save,
            data::print_reset,
            data::print_window,
            data::usage_rows,
            data::usage_entries,
            data::tables,
            data::sections,
            data::forms,
            data::form_data,
            data::values,
            data::orders_load,
            data::military_pick,
            data::military_preview,
            data::military_import,
            data::military_imports,
            data::military_profiles,
            data::blank,
            data::draft,
            data::own,
            data::preview,
            data::salary_count,
            data::sheet_count,
            data::unpaid_sheets,
            data::save_document,
            data::generic_specs,
            data::generic_list,
            data::generic_load,
            data::generic_save,
            data::generic_delete,
            data::delete_document,
            data::lock,
            data::set_lock,
            data::policy_sections,
            data::policy,
            data::policy_save,
            data::policy_delete,
            data::policy_applied,
            data::timesheet,
            data::timesheet_mark,
            data::timesheet_fill,
            data::regimes,
            data::regime_save,
            data::regime_delete,
            data::orders,
            data::order,
            data::order_people,
            data::order_choices,
            data::order_number,
            data::order_save,
            data::order_delete,
            data::order_renew,
            data::logo,
            data::logo_set,
            data::leaves,
            data::leave_save,
            data::leave_delete,
            data::rows,
            data::groups
        ])
        .run(tauri::generate_context!())
        .expect("не вдалося запустити застосунок");
}
