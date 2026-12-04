//! Логотип підприємства для друкованих форм.
use oblik_storage::rusqlite::{Connection, OptionalExtension};
use oblik_storage::{Error, Result};

/// Форми, на яких друкується логотип; затверджені бланки лишаються без нього.
const FORMS: &[&str] = &[
    "order",
    "grid",
    "summary",
    "bill",
    "act",
    "waybill",
    "reconciliation",
    "payslip",
    "os_order",
];

/// Логотип як `data:`-адреса; порожньо — не заданий.
pub fn logo(c: &Connection) -> Result<String> {
    Ok(
        c.query_row("SELECT value FROM settings WHERE key = 'logo'", [], |r| {
            r.get(0)
        })
        .optional()?
        .unwrap_or_default(),
    )
}

/// Записує PNG чи JPEG; порожній рядок прибирає логотип.
pub fn logo_set(c: &Connection, data: &str) -> Result<()> {
    if data.is_empty() {
        c.execute("DELETE FROM settings WHERE key = 'logo'", [])?;
        return Ok(());
    }
    let body = data
        .strip_prefix("data:image/png;base64,")
        .or_else(|| data.strip_prefix("data:image/jpeg;base64,"));
    // рядок вставляється в друковану форму, тому дозволені лише знаки base64
    let plain = body.is_some_and(|b| {
        !b.is_empty()
            && b.bytes()
                .all(|x| x.is_ascii_alphanumeric() || matches!(x, b'+' | b'/' | b'='))
    });
    if !plain {
        return Err(Error("Логотип має бути картинкою PNG або JPEG.".into()));
    }
    if data.len() > 700_000 {
        return Err(Error("Файл логотипа завеликий: до 500 КБ.".into()));
    }
    c.execute(
        "INSERT OR REPLACE INTO settings (key, value) VALUES ('logo', ?1)",
        [data],
    )?;
    Ok(())
}

pub(crate) fn add(c: &Connection, form: &str, html: String) -> Result<String> {
    let data = if FORMS.contains(&form) {
        logo(c)?
    } else {
        String::new()
    };
    Ok(if data.is_empty() {
        html
    } else {
        format!("<p class=\"logo\"><img src=\"{data}\" alt=\"\"></p>\n{html}")
    })
}
