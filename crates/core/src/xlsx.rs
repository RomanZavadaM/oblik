//! Книги для аналізу. Текст з бази записується як inlineStr, формули не створюються.
use crate::{esv_people, esv_review, pit_people, reconcile, reconcile_parties, stock, timesheet};
use oblik_storage::rusqlite::Connection;
use oblik_storage::{Error, Result};
use std::fmt::Write;

const MAIN: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const PKG: &str = "http://schemas.openxmlformats.org/package/2006/relationships";

fn escape(s: &str) -> String {
    s.chars()
        .filter(|&c| {
            matches!(c, '\n' | '\t' | '\r') || (c >= ' ' && c != '\u{fffe}' && c != '\u{ffff}')
        })
        .collect::<String>()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn column(mut n: usize) -> String {
    let mut result = String::new();
    while n > 0 {
        n -= 1;
        result.insert(0, (b'A' + (n % 26) as u8) as char);
        n /= 26;
    }
    result
}

struct Sheet {
    name: &'static str,
    xml: String,
    row: usize,
}

impl Sheet {
    fn new(name: &'static str, widths: &[usize]) -> Self {
        let mut xml = format!(
            r#"<worksheet xmlns="{MAIN}"><sheetPr><pageSetUpPr fitToPage="1"/></sheetPr><sheetViews><sheetView workbookViewId="0">
            <pane xSplit="1" ySplit="2" topLeftCell="B3" activePane="bottomRight" state="frozen"/>
            </sheetView></sheetViews><cols>"#
        );
        for (i, width) in widths.iter().enumerate() {
            let n = i + 1;
            write!(
                xml,
                r#"<col min="{n}" max="{n}" width="{width}" customWidth="1"/>"#
            )
            .unwrap();
        }
        xml.push_str("</cols><sheetData>");
        Self { name, xml, row: 0 }
    }

    fn line(&mut self, cells: &[&str], numbers: std::ops::Range<usize>) {
        self.typed_line(cells, |i| numbers.contains(&i));
    }

    fn typed_line(&mut self, cells: &[&str], numeric: impl Fn(usize) -> bool) {
        self.row += 1;
        let n = self.row;
        let height = if n <= 2 { 32 } else { 20 };
        let tag = format!(r#"<row r="{n}" ht="{height}" customHeight="1">"#);
        self.xml.push_str(&tag);
        for (i, text) in cells.iter().enumerate() {
            let at = format!("{}{n}", column(i + 1));
            if numeric(i) && !text.is_empty() {
                let number = text.replace([' ', '\u{a0}'], "").replace(',', ".");
                if number.parse::<f64>().is_ok_and(f64::is_finite) {
                    write!(self.xml, r#"<c r="{at}" s="3"><v>{number}</v></c>"#).unwrap();
                    continue;
                }
            }
            let style = if n <= 2 { n } else { 0 };
            write!(
                self.xml,
                r#"<c r="{at}" t="inlineStr" s="{style}"><is><t xml:space="preserve">{}</t></is></c>"#,
                escape(text)
            )
            .unwrap();
        }
        self.xml.push_str("</row>");
    }

    fn finish(mut self) -> String {
        self.xml.push_str(
            r#"</sheetData><pageMargins left="0.3" right="0.3" top="0.5" bottom="0.5" header="0.2" footer="0.2"/>
            <pageSetup orientation="landscape" paperSize="9" fitToWidth="1" fitToHeight="0"/></worksheet>"#,
        );
        self.xml
    }
}

const STYLES: &str = r#"<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
<fonts count="2"><font><sz val="11"/><name val="Calibri"/></font>
<font><b/><sz val="11"/><color rgb="FFFFFFFF"/><name val="Calibri"/></font></fonts>
<fills count="4"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill>
<fill><patternFill patternType="solid"><fgColor rgb="FF17365D"/><bgColor indexed="64"/></patternFill></fill>
<fill><patternFill patternType="solid"><fgColor rgb="FF126F70"/><bgColor indexed="64"/></patternFill></fill></fills>
<borders count="1"><border><left/><right/><top/><bottom/><diagonal/></border></borders>
<cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs>
<cellXfs count="4"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/>
<xf numFmtId="0" fontId="1" fillId="2" borderId="0" xfId="0" applyFont="1" applyFill="1"/>
<xf numFmtId="0" fontId="1" fillId="3" borderId="0" xfId="0" applyFont="1" applyFill="1" applyAlignment="1"><alignment wrapText="1" vertical="center"/></xf>
<xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0" applyAlignment="1"><alignment horizontal="right"/></xf></cellXfs>
<cellStyles count="1"><cellStyle name="Normal" xfId="0" builtinId="0"/></cellStyles></styleSheet>"#;

fn package(sheets: Vec<Sheet>) -> Result<Vec<u8>> {
    let mut files = vec![
        (
            "_rels/.rels".to_string(),
            format!(
                r#"<Relationships xmlns="{PKG}"><Relationship Id="rId1" Type="{REL}/officeDocument" Target="xl/workbook.xml"/></Relationships>"#
            ),
        ),
        ("xl/styles.xml".into(), STYLES.into()),
    ];
    let mut types = String::from(
        r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
        <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
        <Default Extension="xml" ContentType="application/xml"/>
        <Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>
        <Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/>"#,
    );
    let mut book = format!(r#"<workbook xmlns="{MAIN}" xmlns:r="{REL}"><sheets>"#);
    let mut rels = format!(
        r#"<Relationships xmlns="{PKG}"><Relationship Id="style" Type="{REL}/styles" Target="styles.xml"/>"#
    );
    for (i, sheet) in sheets.into_iter().enumerate() {
        let n = i + 1;
        let path = format!("worksheets/sheet{n}.xml");
        write!(
            book,
            r#"<sheet name="{}" sheetId="{n}" r:id="rId{n}"/>"#,
            sheet.name
        )
        .unwrap();
        write!(
            rels,
            r#"<Relationship Id="rId{n}" Type="{REL}/worksheet" Target="{path}"/>"#
        )
        .unwrap();
        write!(
            types,
            r#"<Override PartName="/xl/{path}" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>"#
        )
        .unwrap();
        files.push((format!("xl/{path}"), sheet.finish()));
    }
    book.push_str("</sheets></workbook>");
    types.push_str("</Types>");
    rels.push_str("</Relationships>");
    files.push(("[Content_Types].xml".into(), types));
    files.push(("xl/workbook.xml".into(), book));
    files.push(("xl/_rels/workbook.xml.rels".into(), rels));
    zip(files)
}

/// ZIP без стиснення. Усі імена частин сталі латинські, без шляхів з бази.
fn zip(files: Vec<(String, String)>) -> Result<Vec<u8>> {
    let size = |n| u32::try_from(n).map_err(|_| Error("Книга перевищує межу ZIP.".into()));
    let mut out: Vec<u8> = Vec::new();
    let mut directory: Vec<u8> = Vec::new();
    let count = files.len() as u16;
    for (name, body) in files {
        let offset = size(out.len())?;
        let len = size(body.len())?;
        let mut common: Vec<u8> = Vec::new();
        for word in [20u16, 0, 0, 0, 33] {
            common.extend(word.to_le_bytes());
        }
        common.extend(crc32fast::hash(body.as_bytes()).to_le_bytes());
        common.extend(len.to_le_bytes());
        common.extend(len.to_le_bytes());
        common.extend((name.len() as u16).to_le_bytes());
        common.extend([0; 2]);
        out.extend(b"PK\x03\x04");
        out.extend(&common);
        out.extend(name.as_bytes());
        out.extend(body.as_bytes());
        directory.extend(b"PK\x01\x02");
        directory.extend(20u16.to_le_bytes());
        directory.extend(common);
        directory.extend([0; 10]);
        directory.extend(offset.to_le_bytes());
        directory.extend(name.as_bytes());
    }
    let start = size(out.len())?;
    let length = size(directory.len())?;
    out.extend(directory);
    out.extend(b"PK\x05\x06");
    out.extend([0; 4]);
    out.extend(count.to_le_bytes());
    out.extend(count.to_le_bytes());
    out.extend(length.to_le_bytes());
    out.extend(start.to_le_bytes());
    out.extend([0; 2]);
    Ok(out)
}

pub fn esv_xlsx(c: &Connection, month: &str) -> Result<Vec<u8>> {
    let rows = esv_review(c, month)?;
    if rows.is_empty() {
        return Err(Error("За цей місяць немає активних записів ЄСВ.".into()));
    }
    let widths = [34, 40, 16, 14, 18, 18, 18, 18, 18, 18];
    let mut sheet = Sheet::new("ЄСВ", &widths);
    sheet.line(&["Звірка ЄСВ", month, "Контрольні дані"], 0..0);
    sheet.line(
        &[
            "Організація",
            "Стаття",
            "Тип",
            "Записів",
            "База без доплати",
            "Внесок без доплати",
            "База доплати",
            "Доплата",
            "База разом",
            "ЄСВ разом",
        ],
        0..0,
    );
    for row in rows {
        sheet.line(
            &[
                &row.organization,
                &row.article,
                &row.kind,
                &row.records.to_string(),
                &row.base,
                &row.contribution,
                &row.extra_base,
                &row.extra,
                &row.total_base,
                &row.total,
            ],
            3..10,
        );
    }
    package(vec![sheet])
}

pub fn closing_xlsx(c: &Connection, month: &str, overhead: bool) -> Result<Vec<u8>> {
    let rows = crate::closing_review(c, month, overhead)?;
    if rows.is_empty() {
        return Err(Error(
            "Немає сальдо й оборотів за вибраними рахунками.".into(),
        ));
    }
    let mut sheet = Sheet::new("Перевірка", &[40, 16, 42, 20, 18, 18, 18, 18, 18, 18]);
    let mode = if overhead {
        "91 → 791"
    } else {
        "91 окремо"
    };
    sheet.line(
        &["Перед закриттям місяця", month, "Без проведення", mode],
        0..0,
    );
    sheet.line(
        &[
            "Організація",
            "Рахунок",
            "Назва",
            "Рахунок результату",
            "Сальдо поч. Дт",
            "Сальдо поч. Кт",
            "Оборот Дт",
            "Оборот Кт",
            "Сальдо кін. Дт",
            "Сальдо кін. Кт",
        ],
        0..0,
    );
    for row in rows {
        let company = if row.company.is_empty() {
            "Без організації"
        } else {
            &row.company
        };
        let mut cells: Vec<&str> = vec![company, &row.code, &row.title, row.target];
        cells.extend(row.cells.iter().map(String::as_str));
        sheet.line(&cells, 4..10);
    }
    package(vec![sheet])
}

pub fn time_xlsx(c: &Connection, month: &str) -> Result<Vec<u8>> {
    let data = timesheet(c, month)?;
    let widths = [36, 25, 30, 14, 14, 14, 14, 14, 14, 14, 14, 16];
    let mut summary = Sheet::new("Зведення", &widths);
    summary.line(&["Табель", month], 0..0);
    summary.line(
        &[
            "Працівник",
            "Підрозділ",
            "Посада",
            "План, днів",
            "План, год",
            "Факт, днів",
            "Факт, год",
            "Нічні",
            "Вечірні",
            "Надурочні",
            "Вихідні",
            "Без відмітки",
        ],
        0..0,
    );
    let mut days = Sheet::new("За днями", &[36, 16, 14, 14, 14, 14, 14, 14, 24, 52]);
    days.line(&["Відмітки за днями", month], 0..0);
    days.line(
        &[
            "Працівник",
            "Дата",
            "Код",
            "План, год",
            "Факт, год",
            "Нічні",
            "Вечірні",
            "Надурочні",
            "Джерело",
            "До нарахування",
        ],
        0..0,
    );
    let count = data.calendar.len();
    let mut widths = vec![36, 14];
    widths.resize(count + 2, 8);
    widths.extend([12, 12]);
    let mut grid = Sheet::new("Місяць", &widths);
    grid.line(&["Табель за місяць", month], 0..0);
    let labels: Vec<_> = (1..=count).map(|n| n.to_string()).collect();
    let mut header = vec!["Працівник", "Показник"];
    header.extend(labels.iter().map(String::as_str));
    header.extend(["Дні", "Години"]);
    grid.line(&header, 0..0);
    for row in data.rows {
        let mut marks = vec![row.name.as_str(), "Код"];
        marks.extend(row.days.iter().map(|day| day.code.as_str()));
        grid.line(&marks, 0..0);
        let mut amounts = vec![row.name.as_str(), "Години"];
        amounts.extend(row.days.iter().map(|day| day.hours.as_str()));
        let total = (row.worked_days + row.rest_days).to_string();
        amounts.extend([total.as_str(), row.worked_hours.as_str()]);
        grid.line(&amounts, 2..amounts.len());
        summary.line(
            &[
                &row.name,
                &row.department,
                &row.position,
                &row.plan_days.to_string(),
                &row.plan_hours,
                &row.worked_days.to_string(),
                &row.worked_hours,
                &row.night,
                &row.evening,
                &row.overtime,
                &row.rest_days.to_string(),
                &row.missing.to_string(),
            ],
            3..12,
        );
        for (i, cell) in row.days.iter().enumerate() {
            let origin = if cell.out {
                "Поза штатом"
            } else if cell.period {
                "Відсутність"
            } else if cell.planned {
                "З графіка"
            } else if !cell.code.is_empty() {
                "Введено"
            } else {
                ""
            };
            days.line(
                &[
                    &row.name,
                    &format!("{month}-{:02}", i + 1),
                    &cell.code,
                    &cell.plan,
                    &cell.hours,
                    &cell.night,
                    &cell.evening,
                    &cell.overtime,
                    origin,
                    &cell.checks.join(", "),
                ],
                3..8,
            );
        }
    }
    let mut codes = Sheet::new("Позначення", &[20, 20, 88]);
    codes.line(&["Позначення", month], 0..0);
    codes.line(&["Код", "Номер", "Значення"], 0..0);
    for code in data.codes {
        codes.line(&[&code.code, &code.number, &code.title], 0..0);
    }
    package(vec![summary, days, codes, grid])
}

/// Відомість ЄСВ по особах за місяць: контрольні дані регістру, не звіт до ДПС.
pub fn esv_people_xlsx(c: &Connection, month: &str) -> Result<Vec<u8>> {
    let data = esv_people(c, month)?;
    if data.rows.is_empty() {
        return Err(Error("За цей місяць немає активних записів ЄСВ.".into()));
    }
    let widths = [34, 36, 14, 10, 16, 16, 16, 16, 16, 16, 16];
    let mut sheet = Sheet::new("ЄСВ по особах", &widths);
    sheet.line(&["Відомість ЄСВ по особах", month, "Контрольні дані"], 0..0);
    sheet.line(
        &[
            "Організація",
            "Особа",
            "ІПН",
            "Записів",
            "Нараховано",
            "База без доплати",
            "Внесок без доплати",
            "База доплати",
            "Доплата",
            "База разом",
            "ЄСВ разом",
        ],
        0..0,
    );
    for row in data.rows.iter().chain(std::iter::once(&data.totals)) {
        sheet.line(
            &[
                &row.organization,
                &row.person,
                &row.tax_code,
                &row.records.to_string(),
                &row.accrued,
                &row.base,
                &row.contribution,
                &row.extra_base,
                &row.extra,
                &row.total_base,
                &row.total,
            ],
            3..11,
        );
    }
    package(vec![sheet])
}

/// Акт звірки за даними обліку: ті самі рядки, що й на екрані.
pub fn reconcile_xlsx(c: &Connection, party: &str, from: &str, to: &str) -> Result<Vec<u8>> {
    let data = reconcile(c, party, from, to)?;
    let name = reconcile_parties(c)?
        .into_iter()
        .find(|p| p.id == party)
        .map(|p| p.title)
        .unwrap_or_default();
    let widths = [14, 60, 16, 18, 18];
    let mut sheet = Sheet::new("Акт звірки", &widths);
    let period = format!("{} - {}", crate::date_ua(from), crate::date_ua(to));
    sheet.line(&["Акт звірки за даними обліку", &name, &period], 0..0);
    sheet.line(&["Дата", "Документ", "Рахунки", "Дебет", "Кредит"], 0..0);
    let total = |title, debit, credit| ["", title, "", debit, credit];
    let opening = total(
        "Сальдо на початок",
        &data.opening_debit,
        &data.opening_credit,
    );
    sheet.line(&opening, 3..5);
    for row in &data.rows {
        sheet.line(
            &[
                &row.date,
                &row.document,
                &row.accounts,
                &row.debit,
                &row.credit,
            ],
            3..5,
        );
    }
    let turnover = total(
        "Обороти за період",
        &data.turnover_debit,
        &data.turnover_credit,
    );
    sheet.line(&turnover, 3..5);
    let closing = total(
        "Сальдо на кінець",
        &data.closing_debit,
        &data.closing_credit,
    );
    sheet.line(&closing, 3..5);
    package(vec![sheet])
}

/// Залишки й рух запасів: ті самі рядки, що й на екрані.
pub fn stock_xlsx(c: &Connection, from: &str, to: &str) -> Result<Vec<u8>> {
    let data = stock(c, from, to)?;
    let widths = [10, 44, 24, 14, 16, 14, 16, 14, 16, 14, 16];
    let mut sheet = Sheet::new("Запаси", &widths);
    let period = format!("{} - {}", crate::date_ua(from), crate::date_ua(to));
    sheet.line(&["Залишки й рух запасів", &period], 0..0);
    sheet.line(
        &[
            "Рахунок",
            "Номенклатура",
            "Склад",
            "Кількість на початок",
            "Сума на початок",
            "Кількість прихід",
            "Сума прихід",
            "Кількість витрата",
            "Сума витрата",
            "Кількість на кінець",
            "Сума на кінець",
        ],
        0..0,
    );
    for r in &data.rows {
        sheet.line(
            &[
                &r.account,
                &r.item,
                &r.store,
                &r.opening_quantity,
                &r.opening,
                &r.in_quantity,
                &r.incoming,
                &r.out_quantity,
                &r.outgoing,
                &r.closing_quantity,
                &r.closing,
            ],
            3..11,
        );
    }
    let total = [
        "",
        "Разом",
        "",
        "",
        &data.opening,
        "",
        &data.incoming,
        "",
        &data.outgoing,
        "",
        &data.closing,
    ];
    sheet.line(&total, 3..11);
    package(vec![sheet])
}

/// Відомість ПДФО по особах за місяць: лише нараховане, контрольні дані регістру.
pub fn pit_people_xlsx(c: &Connection, month: &str) -> Result<Vec<u8>> {
    let data = pit_people(c, month)?;
    if data.rows.is_empty() {
        return Err(Error("За цей місяць немає активних записів ПДФО.".into()));
    }
    let widths = [34, 36, 14, 30, 10, 16, 16];
    let mut sheet = Sheet::new("ПДФО по особах", &widths);
    sheet.line(
        &["Відомість ПДФО по особах", month, "Контрольні дані"],
        0..0,
    );
    sheet.line(
        &[
            "Організація",
            "Особа",
            "ІПН",
            "Вид доходу",
            "Записів",
            "Нараховано доходу",
            "Нараховано ПДФО",
        ],
        0..0,
    );
    for row in data.rows.iter().chain(std::iter::once(&data.totals)) {
        sheet.line(
            &[
                &row.organization,
                &row.person,
                &row.tax_code,
                &row.income_kind,
                &row.records.to_string(),
                &row.income,
                &row.tax,
            ],
            4..7,
        );
    }
    package(vec![sheet])
}

/// Рядки вже відібрані на екрані. Лише дві останні колонки є сумами.
/// Текст документа, зокрема рядки з «=», не стає формулою.
pub fn turnover_xlsx(rows: &[Vec<String>]) -> Result<Vec<u8>> {
    let width = rows.first().map_or(0, Vec::len);
    if !(3..=16).contains(&width) || rows.iter().any(|r| r.len() != width) {
        return Err(Error("Неправильні колонки звіту.".into()));
    }
    let mut sheet = Sheet::new("Report", &vec![24; width]);
    for (index, row) in rows.iter().enumerate() {
        let cells: Vec<_> = row.iter().map(String::as_str).collect();
        let start = if index < 2 { width } else { width - 2 };
        sheet.line(&cells, start..width);
    }
    package(vec![sheet])
}

/// Експортуємо первинні рядки одного відбору. Зведення за групами
/// не додаємо до тих самих даних повторно.
pub fn register_xlsx(c: &Connection, id: i64, filter: &crate::Filter) -> Result<Vec<u8>> {
    crate::links::ensure(c)?;
    let tx = c.unchecked_transaction()?;
    let title: String = tx.query_row(
        "SELECT title FROM src_table WHERE id=?1
         AND kind IN ('Регістр відомостей','Регістр накопичення')",
        [id],
        |r| r.get(0),
    )?;
    let mut data = crate::table_rows(&tx, id, filter, 0)?;
    let width = data.columns.len();
    if width == 0 || data.total > 10000 || data.total.saturating_mul(width) > 500000 {
        return Err(Error("Звузьте відбір регістру.".into()));
    }
    let numeric = tx
        .prepare("SELECT pos FROM src_column WHERE table_id=?1 AND kind='num'")?
        .query_map([id], |r| r.get::<_, i64>(0))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let flags: Vec<_> = data.positions.iter().map(|p| numeric.contains(p)).collect();
    let mut sheet = Sheet::new("Register", &vec![24; width]);
    sheet.line(&[&title], 0..0);
    let headers: Vec<_> = data.columns.iter().map(String::as_str).collect();
    sheet.line(&headers, 0..0);
    let pages = data.total.div_ceil(crate::PAGE);
    for page in 0..pages {
        if page > 0 {
            data = crate::table_rows(&tx, id, filter, page)?;
        }
        for row in &data.rows {
            let cells: Vec<_> = row.iter().map(String::as_str).collect();
            sheet.typed_line(&cells, |i| flags[i]);
        }
    }
    tx.commit()?;
    package(vec![sheet])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_text_is_never_a_formula() {
        let mut sheet = Sheet::new("A", &[25, 18]);
        sheet.line(&["=1+1 & <x>\u{1}", "1\u{a0}234,50"], 1..2);
        let xml = sheet.finish();
        assert!(xml.contains("=1+1 &amp; &lt;x&gt;"));
        assert!(!xml.contains("<f>"));
        assert!(xml.contains("<v>1234.50</v>"));
        assert_eq!(column(27), "AA");
    }
}
