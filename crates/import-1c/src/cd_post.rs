//! Проведення прямо в КОПІЇ файла `.1CD`: проводки з аналітикою, підсумки рахунків,
//! регістри накопичення з місячними оборотами, службові рухи, ознака «проведений».
//! Рухи беруться з бази Oblik; назви таблиць і полів — з опису самої бази. Позначки NULL
//! і контрольне число виводяться з недавньої проводки з тими самими рахунками.
//! Усе незнайоме відхиляється до першого запису.
use super::clone::{number_text, refuse, set, value};
use super::export::{sources, sql, stored, table_number, Source};
use super::{encode_number, encode_text, number, Database, FieldType, Table};
use oblik_storage::rusqlite::{types::Value, Connection};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io;

// Стан перенесення прив’язано до ID, а не назви чи номера документа.
pub(super) enum Transfer {
    Standalone,
    Inserted,
    Existing,
}

impl Transfer {
    fn report(self, result: String) -> String {
        match self {
            Self::Standalone => result,
            Self::Inserted => format!("додано в копію 1С — {result}"),
            Self::Existing => format!("уже був у копії 1С — {result}"),
        }
    }
}

#[test]
fn skipped_posting_keeps_transfer_outcome() {
    let reason = "пропущено — помилка";
    let added = Transfer::Inserted.report(reason.into());
    let existing = Transfer::Existing.report(reason.into());
    assert!(added.starts_with("додано") && added.ends_with(reason));
    assert!(existing.starts_with("уже був") && existing.ends_with(reason));
    assert_eq!(Transfer::Standalone.report(reason.into()), reason);
}

/// Позначка поточних підсумків: період, до якого входять усі рухи.
const CURRENT: [u8; 7] = [0x39, 0x99, 0x11, 0x01, 0, 0, 0];

/// Внесок значення аналітики в контрольне число сторони проводки.
fn part(kind: &[u8], table: &[u8], reference: &[u8]) -> u32 {
    // «не визначено» (тип 1) входить у число інакше, ніж посилання
    let undefined = if kind == [1] { 0x7fff_ffe7 } else { 0 };
    let word = |i: usize| {
        reference
            .get(i..i + 4)
            .map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    };
    let table = table.iter().fold(0u32, |n, b| n << 8 | u32::from(*b));
    word(12)
        .wrapping_mul(625)
        .wrapping_add(word(0).wrapping_mul(125))
        .wrapping_add(table.wrapping_mul(25))
        .wrapping_add(undefined)
}

/// Нове контрольне число: старе плюс різниця значень. Пари «було, стало» мають бути
/// впорядковані за посиланням виду аналітики.
fn rehash(old: i64, changes: &[(u32, u32)]) -> i64 {
    let mut hash = old as i32 as u32;
    for (i, (was, now)) in changes.iter().enumerate() {
        let weight = 5u32.wrapping_pow((changes.len() - 1 - i) as u32);
        hash = hash.wrapping_add(now.wrapping_sub(*was).wrapping_mul(weight));
    }
    i64::from(hash as i32)
}

fn get<'a>(table: &Table, record: &'a [u8], name: &str) -> io::Result<&'a [u8]> {
    value(table, record, name).ok_or_else(|| refuse(&format!("немає поля {name}")))
}

fn numeric(table: &Table, record: &[u8], name: &str) -> io::Result<i64> {
    let i = table
        .field(name)
        .ok_or_else(|| refuse(&format!("немає поля {name}")))?;
    let field = &table.fields[i];
    let data = &get(table, record, name)?[usize::from(field.nullable)..];
    number(data, field.length.min(2 * data.len() - 1)).ok_or_else(|| refuse("завелике число"))
}

/// Чи заповнене поле: у необов'язкового перший байт — ознака.
fn present(table: &Table, record: &[u8], name: &str) -> bool {
    table.field(name).is_some_and(|i| {
        let field = &table.fields[i];
        !field.nullable || record[field.offset] != 0
    })
}

fn put_number(table: &Table, record: &mut [u8], name: &str, n: i64) -> io::Result<()> {
    let i = table
        .field(name)
        .ok_or_else(|| refuse(&format!("немає поля {name}")))?;
    let bytes = encode_number(&table.fields[i], n)?;
    set(table, record, name, &bytes)
}

fn put_text(table: &Table, record: &mut [u8], name: &str, text: &str) -> io::Result<()> {
    if let Some(i) = table.field(name) {
        let bytes = encode_text(&table.fields[i], text)?;
        set(table, record, name, &bytes)?;
    }
    Ok(())
}

/// Посилання в поле, яке в зразку заповнене (з ознакою NULL, якщо вона є).
fn put_ref(table: &Table, record: &mut [u8], name: &str, id: &[u8; 16]) -> io::Result<()> {
    let Some(i) = table.field(name) else {
        return Ok(());
    };
    if !present(table, record, name) {
        return Ok(());
    }
    let mut bytes = vec![1; usize::from(table.fields[i].nullable)];
    bytes.extend_from_slice(id);
    set(table, record, name, &bytes)
}

/// Текст поля змінної довжини.
fn text_of(table: &Table, record: &[u8], name: &str) -> String {
    let Some(bytes) = value(table, record, name) else {
        return String::new();
    };
    let units: Vec<u16> = bytes
        .get(2..)
        .unwrap_or_default()
        .as_chunks::<2>()
        .0
        .iter()
        .map(|p| u16::from_le_bytes(*p))
        .collect();
    let length = bytes
        .get(..2)
        .map_or(0, |b| usize::from(u16::from_le_bytes([b[0], b[1]])));
    String::from_utf16_lossy(&units[..length.min(units.len())])
        .trim()
        .to_string()
}

/// Поле підсумків порівнюється повністю або без позначки NULL, якщо ключ коротший.
fn same(field: Option<&[u8]>, key: &[u8]) -> bool {
    field.is_some_and(|f| f.len() >= key.len() && &f[f.len() - key.len()..] == key)
}

/// Номер первинного документа без вхідних реквізитів: номер ордера або номер документа
/// без префікса та нулів.
fn primary_number(order: &str, number: &str) -> String {
    if !order.is_empty() {
        return order.to_string();
    }
    let digits = number.rsplit('-').next().unwrap_or(number);
    digits.trim_start_matches('0').to_string()
}

/// Обнуляє всі суми рядка підсумків (роздільники лишаються).
fn clear_amounts(table: &Table, row: &mut [u8]) -> io::Result<()> {
    let names: Vec<String> = table
        .fields
        .iter()
        .filter(|f| f.kind == FieldType::Number && f.precision > 0)
        .map(|f| f.name.clone())
        .collect();
    for name in names {
        if present(table, row, &name) {
            put_number(table, row, &name, 0)?;
        }
    }
    Ok(())
}

/// Таблиці, рядки яких належать документу й зникають при скасуванні проведення.
/// З регістрів розрахунку — лише самі рухи (`_CRG390`), без реєстрації змін і перерахунку.
fn holds_movements(name: &str) -> bool {
    let calculation = name
        .strip_prefix("_CRG")
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    calculation
        || name.starts_with("_ACCUMRG") && !name.starts_with("_ACCUMRGT")
        || name.starts_with("_INFORG")
}

/// Значення потрібної довжини: з позначкою «заповнено» або без неї.
fn fitted(value: &[u8], size: usize) -> Vec<u8> {
    if value.len() >= size {
        return value[value.len() - size..].to_vec();
    }
    let mut out = vec![1; size - value.len()];
    out.extend_from_slice(value);
    out
}

/// Дехто (нарахування зарплати) стає в послідовність кінцем дня, а не часом документа.
fn sequence_time(sample: &[u8], mut when: [u8; 7]) -> [u8; 7] {
    const END: [u8; 3] = [0x23, 0x59, 0x59];
    if sample.len() == 7 && sample[4..] == END {
        when[4..].copy_from_slice(&END);
    }
    when
}

/// Поле `.1CD` за назвою реквізиту.
fn field(source: &Source, name: &str) -> io::Result<String> {
    source
        .columns
        .iter()
        .find(|c| c.name == name)
        .map(|c| format!("_{}", c.field.to_uppercase()))
        .ok_or_else(|| refuse(&format!("в описі бази немає реквізиту {name}")))
}

/// Регістр бухгалтерії та його аналітика за описом бази.
struct Book<'a> {
    names: Source,
    book: &'a Table,
    dims: &'a Table,
}

impl Book<'_> {
    fn plain(&self, name: &str) -> io::Result<String> {
        field(&self.names, name)
    }

    fn reference(&self, name: &str) -> io::Result<String> {
        Ok(format!("{}RREF", field(&self.names, name)?))
    }
}

struct Line {
    line: i64,
    accounts: [[u8; 16]; 2],
    amount: i64,
    quantity: [Option<i64>; 2],
    organization: [u8; 16],
    tax: [[u8; 16]; 2],
    currency: [[u8; 16]; 2],
    foreign: [i64; 2],
    tax_amount: [i64; 2],
    note: String,
    active: bool,
    /// (сторона, вид) → значення
    dims: BTreeMap<(i64, [u8; 16]), Vec<u8>>,
}

/// Недавня проводка з тими самими рахунками.
struct Sample {
    recorder: Vec<u8>,
    row: Vec<u8>,
    dims: Vec<Vec<u8>>,
}

#[derive(Default)]
struct Samples {
    /// (рахунки) → до двох проводок різних документів, новіші першими
    found: HashMap<[[u8; 16]; 2], Vec<Sample>>,
    /// вид аналітики → (тип, таблиця) порожнього значення
    empty: HashMap<Vec<u8>, (Vec<u8>, Vec<u8>)>,
}

/// Зміна сум у рядку підсумків: чим його знайти й що додати.
struct Total {
    table: String,
    keys: Vec<(String, Vec<u8>)>,
    deltas: Vec<(String, i64)>,
}

fn add(totals: &mut Vec<Total>, new: Total) {
    match totals
        .iter_mut()
        .find(|t| t.table == new.table && t.keys == new.keys)
    {
        Some(t) => {
            for (name, delta) in new.deltas {
                match t.deltas.iter_mut().find(|(n, _)| *n == name) {
                    Some((_, d)) => *d += delta,
                    None => t.deltas.push((name, delta)),
                }
            }
        }
        None => totals.push(new),
    }
}

/// Документ, який проводиться.
struct Posting {
    own: Vec<u8>,
    id: [u8; 16],
    kind: u32,
    when: [u8; 7],
    number: String,
    order: String,
    /// Номер і дата вхідного документа — у видів, що їх мають.
    incoming: Option<(String, [u8; 7])>,
}

type Rows<'a> = Vec<(&'a Table, Vec<u8>)>;
type Updates<'a> = Vec<(&'a Table, u64, Vec<u8>)>;

/// Регістри даних первинного документа продовжують існувати після скасування.
fn primary_fields(names: &Source) -> Option<[String; 5]> {
    Some([
        field(names, "Документ").ok()?,
        field(names, "Номер").ok()?,
        field(names, "Дата").ok()?,
        field(names, "ДатаРегистратора").ok()?,
        field(names, "НомерРегистратора").ok()?,
    ])
}

/// Наявний рядок бере участь у повторному проведенні лише один раз.
fn stage_service<'a>(
    table: &'a Table,
    existing: Option<(u64, Vec<u8>)>,
    row: Vec<u8>,
    inserts: &mut Rows<'a>,
    updates: &mut Updates<'a>,
) -> io::Result<()> {
    if let Some((i, old)) = existing {
        if old == row {
            return Ok(());
        }
        for key in &table.indexed {
            if get(table, &old, key)? != get(table, &row, key)? {
                return Err(refuse("змінився ключ службового запису"));
            }
        }
        updates.push((table, i, row));
    } else {
        inserts.push((table, row));
    }
    Ok(())
}

/// Підсумок масової перевірки.
#[derive(Default)]
pub struct Checked {
    pub entries: usize,
    pub exact: usize,
    pub skipped: usize,
    /// поле → у скількох проводках не збіглось
    pub differ: BTreeMap<String, usize>,
}

fn lines(base: &Connection, id: &[u8]) -> io::Result<Vec<Line>> {
    let reference = |v: Option<Vec<u8>>| v.and_then(|v| stored(&v)).unwrap_or([0; 16]);
    let mut query = base
        .prepare_cached(
            "SELECT line, dt, ct, amount, qty_dt, qty_ct, org, tax_dt, tax_ct,
                    ifnull(note, ''), active, cur_dt, cur_ct,
                    ifnull(fx_dt, 0), ifnull(fx_ct, 0), ifnull(nu_dt, 0), ifnull(nu_ct, 0)
             FROM entry WHERE doc = ?1 ORDER BY line",
        )
        .map_err(sql)?;
    let mut rows = query.query([id]).map_err(sql)?;
    let mut lines = Vec::new();
    while let Some(r) = rows.next().map_err(sql)? {
        lines.push(Line {
            line: r.get(0).map_err(sql)?,
            accounts: [
                reference(r.get(1).map_err(sql)?),
                reference(r.get(2).map_err(sql)?),
            ],
            amount: r.get(3).map_err(sql)?,
            quantity: [r.get(4).map_err(sql)?, r.get(5).map_err(sql)?],
            organization: reference(r.get(6).map_err(sql)?),
            tax: [
                reference(r.get(7).map_err(sql)?),
                reference(r.get(8).map_err(sql)?),
            ],
            currency: [
                reference(r.get(11).map_err(sql)?),
                reference(r.get(12).map_err(sql)?),
            ],
            foreign: [r.get(13).map_err(sql)?, r.get(14).map_err(sql)?],
            tax_amount: [r.get(15).map_err(sql)?, r.get(16).map_err(sql)?],
            note: r.get(9).map_err(sql)?,
            active: r.get(10).map_err(sql)?,
            dims: BTreeMap::new(),
        });
    }
    let mut query = base
        .prepare_cached("SELECT line, side, kind, value FROM entry_dim WHERE doc = ?1")
        .map_err(sql)?;
    let mut rows = query.query([id]).map_err(sql)?;
    while let Some(r) = rows.next().map_err(sql)? {
        let line: i64 = r.get(0).map_err(sql)?;
        let side: i64 = r.get(1).map_err(sql)?;
        let kind = reference(r.get(2).map_err(sql)?);
        let value: Option<Vec<u8>> = r.get::<_, Option<Vec<u8>>>(3).unwrap_or(None);
        if let (Some(value), Some(l)) = (value, lines.iter_mut().find(|l| l.line == line)) {
            l.dims.insert((side, kind), value);
        }
    }
    Ok(lines)
}

fn book<'a>(base: &Connection, tables: &'a [Table]) -> io::Result<Book<'a>> {
    let find = |n: &str| {
        tables
            .iter()
            .find(|t| t.name == n)
            .ok_or_else(|| refuse(&format!("немає таблиці {n}")))
    };
    let one = |pattern: &str| {
        let mut found = sources(base, pattern)?;
        if found.len() != 1 {
            return Err(refuse("регістр бухгалтерії має бути один"));
        }
        found.pop().ok_or_else(|| refuse("немає регістру"))
    };
    let names = one("AccRg[0-9]*")?;
    let dims = one("AccRgED*")?;
    Ok(Book {
        book: find(&names.target)?,
        dims: find(&dims.target)?,
        names,
    })
}

/// Рядок проводки та рядки аналітики її дебету й кредиту.
type Composed = (Vec<u8>, [Vec<Vec<u8>>; 2]);

/// Внесок руху регістру накопичення в підсумки (`sign` -1 — відняти). Регістр залишків
/// (з видом руху) веде поточний залишок, регістр оборотів — місячні обороти; регістр без
/// таблиці підсумків їх не має.
fn movement_total(
    tables: &[Table],
    register: &Table,
    row: &[u8],
    sign: i64,
) -> io::Result<Option<Total>> {
    let fields: HashSet<&str> = register.fields.iter().map(|f| f.name.as_str()).collect();
    let balance = register.field("_RECORDKIND").is_some();
    let table = tables.iter().find(|t| {
        t.name.starts_with("_ACCUMRGT")
            && t.name.starts_with("_ACCUMRGTN") != balance
            && t.fields
                .iter()
                .filter(|f| f.name.starts_with("_FLD"))
                .all(|f| fields.contains(f.name.as_str()))
            && t.fields.iter().any(|f| f.precision > 0)
    });
    let Some(table) = table else {
        if balance {
            return Err(refuse("немає залишків регістру"));
        }
        return Ok(None);
    };
    let (period, sign) = if balance {
        // вид руху: 0 — прихід, 1 — видаток
        let expense = numeric(register, row, "_RECORDKIND")? != 0;
        (CURRENT.to_vec(), if expense { -sign } else { sign })
    } else {
        let mut month = get(register, row, "_PERIOD")?.to_vec();
        if month.len() == 7 {
            month[3] = 1;
            month[4..].fill(0);
        }
        (month, sign)
    };
    let mut keys = vec![("_PERIOD".to_string(), period)];
    let mut deltas = Vec::new();
    for f in table.fields.iter().filter(|f| f.name.starts_with("_FLD")) {
        // ресурс — дробове число, вимір — решта
        if f.kind == FieldType::Number && f.precision > 0 {
            if present(register, row, &f.name) {
                deltas.push((f.name.clone(), sign * numeric(register, row, &f.name)?));
            }
        } else {
            keys.push((f.name.clone(), get(register, row, &f.name)?.to_vec()));
        }
    }
    Ok(Some(Total {
        table: table.name.clone(),
        keys,
        deltas,
    }))
}

/// Перелік об'єктів та покажчики за документом: без них не відомо, з якого довідника
/// значення аналітики.
fn prepare(base: &Connection) -> io::Result<()> {
    oblik_storage::objects(base).map_err(|e| io::Error::other(e.to_string()))?;
    base.execute_batch(
        "CREATE INDEX IF NOT EXISTS entry_by_doc ON entry (doc);
         CREATE INDEX IF NOT EXISTS entry_dim_by_doc ON entry_dim (doc);",
    )
    .map_err(sql)
}

/// Рядки проводки та її аналітики з даних Oblik поверх зразка.
fn compose(
    base: &Connection,
    book: &Book,
    samples: &Samples,
    sample: &Sample,
    line: &Line,
    id: &[u8; 16],
    when: &[u8],
) -> io::Result<Composed> {
    let (table, dims) = (book.book, book.dims);
    let mut entry = sample.row.clone();
    set(table, &mut entry, "_PERIOD", when)?;
    set(table, &mut entry, "_RECORDERRREF", id)?;
    put_number(table, &mut entry, "_LINENO", line.line)?;
    set(table, &mut entry, "_ACTIVE", &[u8::from(line.active)])?;
    let organization = book.reference("Организация")?;
    put_ref(table, &mut entry, &organization, &line.organization)?;
    put_number(table, &mut entry, &book.plain("Сумма")?, line.amount)?;
    put_text(table, &mut entry, &book.plain("Содержание")?, &line.note)?;
    put_text(table, &mut entry, &book.plain("НомерЖурнала")?, "")?;
    let mut sides: [Vec<Vec<u8>>; 2] = [Vec::new(), Vec::new()];
    for (side, suffix) in [(0usize, "Dt"), (1, "Ct")] {
        let tax = book.reference(&format!("НалоговоеНазначение{suffix}"))?;
        put_ref(table, &mut entry, &tax, &line.tax[side])?;
        let quantity = book.plain(&format!("Количество{suffix}"))?;
        if present(table, &entry, &quantity) {
            put_number(
                table,
                &mut entry,
                &quantity,
                line.quantity[side].unwrap_or(0),
            )?;
        }
        let currency = book.reference(&format!("Валюта{suffix}"))?;
        put_ref(table, &mut entry, &currency, &line.currency[side])?;
        for (name, amount) in [
            ("ВалютнаяСумма", line.foreign[side]),
            ("СуммаНУ", line.tax_amount[side]),
        ] {
            let name = book.plain(&format!("{name}{suffix}"))?;
            if present(table, &entry, &name) {
                put_number(table, &mut entry, &name, amount)?;
            }
        }
        let flag = [0x10 | side as u8];
        let mut rows: Vec<Vec<u8>> = sample
            .dims
            .iter()
            .filter(|d| value(dims, d, "_CORRESPOND") == Some(&flag[..]))
            .cloned()
            .collect();
        rows.sort_by(|a, b| value(dims, a, "_KINDRREF").cmp(&value(dims, b, "_KINDRREF")));
        let mut changes = Vec::new();
        for row in &mut rows {
            let kind: [u8; 16] = get(dims, row, "_KINDRREF")?
                .try_into()
                .map_err(|_| refuse("незрозумілий вид аналітики"))?;
            let was = part(
                get(dims, row, "_VALUE_TYPE")?,
                get(dims, row, "_VALUE_RTREF")?,
                get(dims, row, "_VALUE_RRREF")?,
            );
            match line.dims.get(&(side as i64, kind)) {
                Some(new) => {
                    let reference =
                        stored(new).ok_or_else(|| refuse("аналітика не є посиланням"))?;
                    set(dims, row, "_VALUE_TYPE", &[8])?;
                    set(dims, row, "_VALUE_RRREF", &reference)?;
                    if let Some(number) = table_number(base, new) {
                        set(dims, row, "_VALUE_RTREF", &number.to_be_bytes())?;
                    }
                }
                None => {
                    // порожнє значення: тип і таблиця, звичні для цього виду
                    if let Some((kind_type, number)) = samples.empty.get(&kind[..]) {
                        set(dims, row, "_VALUE_TYPE", kind_type)?;
                        set(dims, row, "_VALUE_RTREF", number)?;
                        set(dims, row, "_VALUE_RRREF", &[0; 16])?;
                    } else if get(dims, row, "_VALUE_RRREF")? != [0; 16] {
                        set(dims, row, "_VALUE_TYPE", &[1])?;
                        set(dims, row, "_VALUE_RTREF", &[0; 4])?;
                        set(dims, row, "_VALUE_RRREF", &[0; 16])?;
                    }
                }
            }
            let now = part(
                get(dims, row, "_VALUE_TYPE")?,
                get(dims, row, "_VALUE_RTREF")?,
                get(dims, row, "_VALUE_RRREF")?,
            );
            changes.push((was, now));
            set(dims, row, "_PERIOD", when)?;
            set(dims, row, "_RECORDERRREF", id)?;
            put_number(dims, row, "_LINENO", line.line)?;
        }
        let hash = format!("_EDHASH{}", suffix.to_uppercase());
        let new = rehash(numeric(table, &sample.row, &hash)?, &changes);
        put_number(table, &mut entry, &hash, new)?;
        sides[side] = rows;
    }
    Ok((entry, sides))
}

impl Database {
    /// Як `records`, але з номером запису.
    fn scan(&mut self, table: &Table, each: &mut dyn FnMut(u64, &[u8])) -> io::Result<()> {
        let data = self.object(table.data)?;
        let record = table.record as u64;
        let per_read = ((1 << 20) / table.record).max(1) as u64;
        let total = data.length / record;
        let mut buffer = Vec::new();
        let mut next = 0;
        while next < total {
            let count = per_read.min(total - next);
            buffer.resize((count * record) as usize, 0);
            self.read(&data, next * record, &mut buffer)?;
            for (i, r) in buffer.chunks(table.record).enumerate() {
                if r[0] == 0 {
                    each(next + i as u64, r);
                }
            }
            next += count;
        }
        Ok(())
    }

    fn rewrite(&mut self, table: &Table, index: u64, record: &[u8]) -> io::Result<()> {
        let data = self.object(table.data)?;
        self.write(&data, index * table.record as u64, record)
    }

    /// Зразки проводок для всіх пар рахунків: один прохід по регістру та аналітиці.
    fn samples(&mut self, book: &Book) -> io::Result<Samples> {
        let (table, dims) = (book.book, book.dims);
        let mut samples = Samples::default();
        self.scan(table, &mut |_, r| {
            let account = |n: &str| -> [u8; 16] {
                value(table, r, n)
                    .and_then(|v| v.try_into().ok())
                    .unwrap_or([0; 16])
            };
            let pair = [account("_ACCOUNTDTRREF"), account("_ACCOUNTCTRREF")];
            let recorder = value(table, r, "_RECORDERRREF").unwrap_or(&[]);
            let period = value(table, r, "_PERIOD").unwrap_or(&[]);
            let list = samples.found.entry(pair).or_default();
            let newer = |s: &Sample| value(table, &s.row, "_PERIOD").unwrap_or(&[]) < period;
            let at = list.iter().position(newer).unwrap_or(list.len());
            if at < 2 && !list.iter().take(at).any(|s| s.recorder == recorder) {
                list.insert(
                    at,
                    Sample {
                        recorder: recorder.to_vec(),
                        row: r.to_vec(),
                        dims: Vec::new(),
                    },
                );
                let mut seen = HashSet::new();
                list.retain(|s| seen.insert(s.recorder.clone()));
                list.truncate(2);
            }
        })?;
        let line_of = |t: &Table, r: &[u8]| {
            let mut key = value(t, r, "_RECORDERRREF").unwrap_or(&[]).to_vec();
            key.extend_from_slice(value(t, r, "_LINENO").unwrap_or(&[]));
            key
        };
        let mut wanted: HashMap<Vec<u8>, Vec<Vec<u8>>> = HashMap::new();
        for sample in samples.found.values().flatten() {
            wanted.insert(line_of(table, &sample.row), Vec::new());
        }
        let mut empty = HashMap::new();
        self.scan(dims, &mut |_, r| {
            if let Some(list) = wanted.get_mut(&line_of(dims, r)) {
                list.push(r.to_vec());
            }
            let field = |n: &str| value(dims, r, n).unwrap_or(&[]).to_vec();
            if value(dims, r, "_VALUE_RRREF") == Some(&[0; 16][..]) {
                empty.insert(
                    field("_KINDRREF"),
                    (field("_VALUE_TYPE"), field("_VALUE_RTREF")),
                );
            }
        })?;
        for sample in samples.found.values_mut().flatten() {
            sample.dims = wanted
                .get(&line_of(table, &sample.row))
                .cloned()
                .unwrap_or_default();
        }
        samples.empty = empty;
        Ok(samples)
    }

    /// Масова перевірка без запису: проводки останніх `last` документів складаються з даних
    /// Oblik за зразком ІНШОГО документа й порівнюються з тим, що лежить у файлі.
    pub fn check_posting(&mut self, base: &Connection, last: usize) -> io::Result<Checked> {
        prepare(base)?;
        let tables = self.tables()?;
        let book = book(base, &tables)?;
        let samples = self.samples(&book)?;
        let table = book.book;
        let mut recent: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
        let mut actual: HashMap<(Vec<u8>, i64), Vec<u8>> = HashMap::new();
        self.scan(table, &mut |_, r| {
            let period = value(table, r, "_PERIOD").unwrap_or(&[]).to_vec();
            let recorder = value(table, r, "_RECORDERRREF").unwrap_or(&[]).to_vec();
            let line = numeric(table, r, "_LINENO").unwrap_or(0);
            recent.push((period, recorder.clone()));
            actual.insert((recorder, line), r.to_vec());
        })?;
        recent.sort_by(|a, b| b.cmp(a));
        let mut seen = HashSet::new();
        let documents: Vec<Vec<u8>> = recent
            .into_iter()
            .map(|(_, d)| d)
            .filter(|d| seen.insert(d.clone()))
            .take(last)
            .collect();
        let mut dims_of: HashMap<(Vec<u8>, i64), Vec<Vec<u8>>> = HashMap::new();
        let wanted: HashSet<&Vec<u8>> = documents.iter().collect();
        let dims = book.dims;
        self.scan(dims, &mut |_, r| {
            let recorder = value(dims, r, "_RECORDERRREF").unwrap_or(&[]).to_vec();
            if wanted.contains(&recorder) {
                let line = numeric(dims, r, "_LINENO").unwrap_or(0);
                dims_of
                    .entry((recorder, line))
                    .or_default()
                    .push(r.to_vec());
            }
        })?;
        let journal = book.plain("НомерЖурнала")?;
        let mut checked = Checked::default();
        for recorder in &documents {
            let id: [u8; 16] = recorder
                .as_slice()
                .try_into()
                .map_err(|_| refuse("незрозуміле посилання"))?;
            // Oblik зберігає посилання з переставленими байтами
            let mut own = vec![0; 16];
            for i in 0..8 {
                own[i] = id[15 - i];
                own[8 + i] = id[i];
            }
            for line in lines(base, &own)? {
                let Some(real) = actual.get(&(recorder.clone(), line.line)) else {
                    continue;
                };
                let Some(sample) = samples
                    .found
                    .get(&line.accounts)
                    .and_then(|l| l.iter().find(|s| s.recorder != *recorder))
                else {
                    checked.skipped += 1;
                    continue;
                };
                let when = get(table, real, "_PERIOD")?;
                let (mut entry, sides) = compose(base, &book, &samples, sample, &line, &id, when)?;
                let kind = get(table, real, "_RECORDERTREF")?;
                set(table, &mut entry, "_RECORDERTREF", kind)?;
                checked.entries += 1;
                let mut wrong = Vec::new();
                for f in &table.fields {
                    let at = f.offset..f.offset + f.size();
                    if f.name != journal && entry[at.clone()] != real[at] {
                        wrong.push(f.name.clone());
                    }
                }
                let mut mine: Vec<Vec<u8>> = sides.into_iter().flatten().collect();
                for row in &mut mine {
                    set(dims, row, "_RECORDERTREF", kind)?;
                }
                let mut theirs: Vec<Vec<u8>> = dims_of
                    .get(&(recorder.clone(), line.line))
                    .cloned()
                    .unwrap_or_default();
                mine.sort();
                theirs.sort();
                if mine != theirs {
                    wrong.push("аналітика".to_string());
                }
                if wrong.is_empty() {
                    checked.exact += 1;
                }
                for name in wrong {
                    *checked.differ.entry(name).or_default() += 1;
                }
            }
        }
        Ok(checked)
    }

    /// Проводить усі перенесені з Oblik непроведені документи.
    pub fn post_documents(&mut self, base: &Connection) -> io::Result<Vec<(String, String)>> {
        let mut query = base
            .prepare("SELECT id FROM own_doc ORDER BY saved, rowid")
            .map_err(sql)?;
        let own: Vec<Vec<u8>> = query
            .query_map([], |r| r.get(0))
            .map_err(sql)?
            .collect::<Result<_, _>>()
            .map_err(sql)?;
        let mut completed = 0;
        let rows = own.into_iter().map(|id| (id, Transfer::Standalone));
        self.post_ids(base, rows.collect(), &mut completed)
    }

    pub(super) fn post_ids(
        &mut self,
        base: &Connection,
        own: Vec<(Vec<u8>, Transfer)>,
        completed: &mut usize,
    ) -> io::Result<Vec<(String, String)>> {
        if own.is_empty() {
            return Ok(Vec::new());
        }
        prepare(base)?;
        let tables = self.tables()?;
        let book = book(base, &tables)?;
        let samples = self.samples(&book)?;
        Ok(own
            .into_iter()
            .map(|(id, transfer)| {
                let name = super::apply::title(base, &id);
                let result = match self.post(base, &tables, &book, &samples, &id) {
                    Ok(rows) => {
                        *completed += 1;
                        format!("проведено, нових рядків руху {rows}")
                    }
                    Err(e) => format!("пропущено — {e}"),
                };
                (name, transfer.report(result))
            })
            .collect())
    }

    /// Скасовує проведення всіх введених в Oblik документів, які проведені в копії.
    pub fn unpost_documents(&mut self, base: &Connection) -> io::Result<Vec<(String, String)>> {
        let mut completed = 0;
        self.unpost_counted(base, &mut completed)
    }

    pub(super) fn unpost_counted(
        &mut self,
        base: &Connection,
        completed: &mut usize,
    ) -> io::Result<Vec<(String, String)>> {
        prepare(base)?;
        let own: Vec<Vec<u8>> = base
            .prepare("SELECT id FROM own_doc ORDER BY saved DESC, rowid DESC")
            .map_err(sql)?
            .query_map([], |r| r.get(0))
            .map_err(sql)?
            .collect::<Result<_, _>>()
            .map_err(sql)?;
        let tables = self.tables()?;
        let book = book(base, &tables)?;
        Ok(own
            .into_iter()
            .map(|id| {
                let name = super::apply::title(base, &id);
                let result = match self.unpost(base, &tables, &book, &id) {
                    Ok(rows) => {
                        *completed += 1;
                        format!("проведення скасовано, вилучено рядків {rows}")
                    }
                    Err(e) => format!("пропущено — {e}"),
                };
                (name, result)
            })
            .collect())
    }

    /// Номери й вміст записів, у яких поле `name` дорівнює `wanted`.
    fn located(
        &mut self,
        table: &Table,
        name: &str,
        wanted: &[u8],
    ) -> io::Result<Vec<(u64, Vec<u8>)>> {
        let mut found = Vec::new();
        self.scan(table, &mut |i, r| {
            if value(table, r, name) == Some(wanted) {
                found.push((i, r.to_vec()));
            }
        })?;
        Ok(found)
    }

    fn unpost(
        &mut self,
        base: &Connection,
        tables: &[Table],
        book: &Book,
        own: &[u8],
    ) -> io::Result<usize> {
        let id = stored(own).ok_or_else(|| refuse("неправильне посилання"))?;
        let kind = table_number(base, own).ok_or_else(|| refuse("вид документа невідомий"))?;
        let find = |n: &str| tables.iter().find(|t| t.name == n);
        let document =
            find(&format!("_DOCUMENT{kind}")).ok_or_else(|| refuse("такої таблиці немає"))?;
        let (position, mut record) = self
            .located(document, "_IDRREF", &id)?
            .pop()
            .ok_or_else(|| refuse("документ ще не перенесений у копію"))?;
        if get(document, &record, "_POSTED")? == [0] {
            return Err(refuse("не проведений"));
        }
        let (table, dims) = (book.book, book.dims);
        let mut totals: Vec<Total> = Vec::new();
        let mut doomed: Vec<(&Table, u64)> = Vec::new();
        let analytics = self.located(dims, "_RECORDERRREF", &id)?;
        for (number, entry) in self.located(table, "_RECORDERRREF", &id)? {
            // проводка читається назад, щоб відняти її з підсумків
            let amount = |name: &str| -> io::Result<i64> {
                let name = book.plain(name)?;
                if present(table, &entry, &name) {
                    numeric(table, &entry, &name)
                } else {
                    Ok(0)
                }
            };
            let account = |name: &str| -> io::Result<[u8; 16]> {
                get(table, &entry, name)?
                    .try_into()
                    .map_err(|_| refuse("незрозумілий рахунок"))
            };
            let line = Line {
                line: numeric(table, &entry, "_LINENO")?,
                accounts: [account("_ACCOUNTDTRREF")?, account("_ACCOUNTCTRREF")?],
                amount: -amount("Сумма")?,
                quantity: [
                    Some(-amount("КоличествоDt")?),
                    Some(-amount("КоличествоCt")?),
                ],
                organization: [0; 16],
                tax: [[0; 16]; 2],
                currency: [[0; 16]; 2],
                foreign: [-amount("ВалютнаяСуммаDt")?, -amount("ВалютнаяСуммаCt")?],
                tax_amount: [-amount("СуммаНУDt")?, -amount("СуммаНУCt")?],
                note: String::new(),
                active: true,
                dims: BTreeMap::new(),
            };
            let active = get(table, &entry, "_ACTIVE")? != [0];
            let own_line = get(table, &entry, "_LINENO")?;
            for side in 0..2 {
                let flag = [0x10 | side as u8];
                let rows: Vec<Vec<u8>> = analytics
                    .iter()
                    .map(|(_, r)| r)
                    .filter(|r| {
                        value(dims, r, "_LINENO") == Some(own_line)
                            && value(dims, r, "_CORRESPOND") == Some(&flag[..])
                    })
                    .cloned()
                    .collect();
                if active {
                    self.account_totals(
                        base,
                        tables,
                        book,
                        &entry,
                        side,
                        &rows,
                        &line,
                        &mut totals,
                    )?;
                }
            }
            doomed.push((table, number));
        }
        doomed.extend(analytics.iter().map(|(i, _)| (dims, *i)));

        let primary: HashSet<_> = sources(base, "InfoRg[0-9]*")?
            .into_iter()
            .filter(|s| primary_fields(s).is_some())
            .map(|s| s.target)
            .collect();
        for register in tables
            .iter()
            .filter(|t| !primary.contains(&t.name))
            .filter(|t| holds_movements(&t.name) && t.field("_RECORDERRREF").is_some())
        {
            let rows = self.located(register, "_RECORDERRREF", &id)?;
            if register.name.starts_with("_ACCUMRG") {
                for (_, row) in &rows {
                    if get(register, row, "_ACTIVE")? == [0] {
                        continue;
                    }
                    if let Some(total) = movement_total(tables, register, row, -1)? {
                        add(&mut totals, total);
                    }
                }
            }
            doomed.extend(rows.into_iter().map(|(i, _)| (register, i)));
        }
        // рядка залишку може не бути, якщо залишок був нульовим: тоді він заводиться
        let mut fresh: Rows = Vec::new();
        let changed = self.apply_totals(tables, &totals, &mut fresh)?;
        for (table, row) in &fresh {
            self.can_insert(table, row)?;
        }

        let rows = doomed.len();
        for (table, number) in doomed {
            let number = u32::try_from(number).map_err(|_| refuse("забагато записів"))?;
            self.delete_record(table, number)?;
        }
        for (table, row) in fresh {
            self.insert_record(table, &row)?;
        }
        for (table, i, row) in changed {
            self.rewrite(table, i, &row)?;
        }
        set(document, &mut record, "_POSTED", &[0])?;
        self.next_version(document, &mut record)?;
        self.rewrite(document, position, &record)?;
        for table in tables
            .iter()
            .filter(|t| t.name.starts_with("_DOCUMENTJOURNAL"))
        {
            for (i, mut row) in self.located(table, "_DOCUMENTRREF", &id)? {
                set(table, &mut row, "_POSTED", &[0])?;
                self.rewrite(table, i, &row)?;
            }
        }
        Ok(rows)
    }

    /// Види аналітики рахунку по порядку та ознака «лише обороти».
    fn kinds(
        &mut self,
        base: &Connection,
        tables: &[Table],
        account: &[u8],
    ) -> io::Result<Vec<([u8; 16], bool)>> {
        let mut found = BTreeMap::new();
        for names in sources(base, "Acc[0-9]*.ExtDim*")? {
            let Some(table) = tables.iter().find(|t| t.name == names.target) else {
                continue;
            };
            let chart = names.target.split("_EXTDIM").next().unwrap_or_default();
            for row in self.matching(table, &format!("{chart}_IDRREF"), account)? {
                let kind: [u8; 16] = get(table, &row, "_DIMKINDRREF")?
                    .try_into()
                    .map_err(|_| refuse("незрозумілий вид аналітики"))?;
                let turnover = get(table, &row, "_TURNOVERONLY")?.last() != Some(&0);
                found.insert(numeric(table, &row, "_LINENO")?, (kind, turnover));
            }
        }
        Ok(found.into_values().collect())
    }

    /// Підсумки рахунку для однієї сторони проводки.
    #[allow(clippy::too_many_arguments)]
    fn account_totals(
        &mut self,
        base: &Connection,
        tables: &[Table],
        book: &Book,
        entry: &[u8],
        side: usize,
        rows: &[Vec<u8>],
        line: &Line,
        totals: &mut Vec<Total>,
    ) -> io::Result<()> {
        let (table, dims) = (book.book, book.dims);
        let suffix = ["Dt", "Ct"][side];
        let upper = suffix.to_uppercase();
        let sign = if side == 0 { 1 } else { -1 };
        let account = line.accounts[side];
        let kinds = self.kinds(base, tables, &account)?;
        if kinds.len() != rows.len() {
            return Err(refuse("аналітика зразка не збігається з планом рахунків"));
        }
        let amount = book.plain("Сумма")?;
        let organization = book.reference("Организация")?;
        let mut keys = vec![
            ("_ACCOUNTRREF".to_string(), account.to_vec()),
            ("_PERIOD".to_string(), CURRENT.to_vec()),
            (
                organization.clone(),
                get(table, entry, &organization)?.to_vec(),
            ),
        ];
        for name in ["Валюта", "НалоговоеНазначение"] {
            let from = book.reference(&format!("{name}{suffix}"))?;
            // у підсумках вимір чи ресурс один на обидві сторони
            let to = from.replace(&format!("{upper}RREF"), "RREF");
            keys.push((to, get(table, entry, &from)?.to_vec()));
        }
        // кількість, валютна й податкова суми: лише там, де рахунок їх веде
        let mut resources = Vec::new();
        for (name, amount) in [
            ("Количество", line.quantity[side].unwrap_or(0)),
            ("ВалютнаяСумма", line.foreign[side]),
            ("СуммаНУ", line.tax_amount[side]),
        ] {
            let from = book.plain(&format!("{name}{suffix}"))?;
            if present(table, entry, &from) {
                resources.push((from.trim_end_matches(&upper).to_string(), sign * amount));
            }
        }
        let mut levels = vec![0];
        if !kinds.is_empty() {
            levels.push(kinds.len());
        }
        for level in levels {
            let prefix = format!("_ACCRGAT{level}");
            let totals_table = tables
                .iter()
                .find(|t| t.name.starts_with(&prefix) && t.field(&amount).is_some())
                .ok_or_else(|| refuse("немає таблиці підсумків"))?;
            let mut keys = keys.clone();
            for (i, (kind, turnover)) in kinds.iter().enumerate().take(level) {
                let dim = rows
                    .iter()
                    .find(|r| value(dims, r, "_KINDRREF") == Some(&kind[..]))
                    .ok_or_else(|| refuse("немає значення виду аналітики"))?;
                for piece in ["TYPE", "RTREF", "RRREF"] {
                    let name = format!("_VALUE{}_{piece}", i + 1);
                    let at = totals_table
                        .field(&name)
                        .ok_or_else(|| refuse("немає поля підсумків"))?;
                    let size = totals_table.fields[at].size();
                    // оборотна аналітика в залишках порожня (NULL)
                    let bytes = if *turnover {
                        vec![0; size]
                    } else {
                        let from = get(dims, dim, &format!("_VALUE_{piece}"))?;
                        let mut bytes = vec![1; size.saturating_sub(from.len())];
                        bytes.extend_from_slice(from);
                        bytes
                    };
                    keys.push((name, bytes));
                }
            }
            // чого немає в ключі цієї таблиці, те не порівнюється
            keys.retain(|(name, _)| totals_table.field(name).is_some());
            let mut deltas = vec![(amount.clone(), sign * line.amount)];
            deltas.extend(
                resources
                    .iter()
                    .filter(|(name, _)| totals_table.field(name).is_some())
                    .cloned(),
            );
            add(
                totals,
                Total {
                    table: totals_table.name.clone(),
                    keys,
                    deltas,
                },
            );
        }
        Ok(())
    }

    fn post(
        &mut self,
        base: &Connection,
        tables: &[Table],
        book: &Book,
        samples: &Samples,
        own: &[u8],
    ) -> io::Result<usize> {
        let id = stored(own).ok_or_else(|| refuse("неправильне посилання"))?;
        let kind = table_number(base, own).ok_or_else(|| refuse("вид документа невідомий"))?;
        let header = sources(base, &format!("Document{kind}"))?
            .pop()
            .ok_or_else(|| refuse("це не документ"))?;
        let find = |n: &str| tables.iter().find(|t| t.name == n);
        let document = find(&header.target).ok_or_else(|| refuse("такої таблиці немає"))?;
        let mut position = None;
        self.scan(document, &mut |i, r| {
            if value(document, r, "_IDRREF") == Some(&id[..]) {
                position = Some((i, r.to_vec()));
            }
        })?;
        let (position, mut record) =
            position.ok_or_else(|| refuse("документ ще не перенесений у копію"))?;
        if get(document, &record, "_POSTED")? != [0] {
            return Err(refuse("уже проведений"));
        }
        if get(document, &record, "_MARKED")? != [0] {
            return Err(refuse("документ у копії позначено на вилучення"));
        }
        super::export::verify_header(base, &header, document, own, &record)?;
        self.verify_parts(base, tables, own, kind, &header)?;
        let incoming = match (
            field(&header, "НомерВходящегоДокумента"),
            field(&header, "ДатаВходящегоДокумента"),
        ) {
            (Ok(number), Ok(date)) => {
                let date = value(document, &record, &date)
                    .and_then(|d| d.get(d.len().saturating_sub(7)..)?.try_into().ok());
                Some((text_of(document, &record, &number), date.unwrap_or([0; 7])))
            }
            _ => None,
        };
        let posting = Posting {
            incoming,
            own: own.to_vec(),
            id,
            kind,
            when: get(document, &record, "_DATE_TIME")?
                .try_into()
                .map_err(|_| refuse("незрозуміла дата"))?,
            number: number_text(document, &record),
            order: field(&header, "НомерОрдера")
                .map(|f| text_of(document, &record, &f))
                .unwrap_or_default(),
        };
        // відомості та деякі інші документи проводок не мають, лише регістри
        let lines = lines(base, own)?;
        let table = book.book;
        let recorder = posting.kind.to_be_bytes();
        let mut inserts: Rows = Vec::new();
        let mut totals: Vec<Total> = Vec::new();
        for line in &lines {
            let sample = samples
                .found
                .get(&line.accounts)
                .and_then(|l| l.first())
                .ok_or_else(|| refuse("у базі ще не було проводки з такими рахунками"))?;
            let (mut entry, mut sides) = compose(
                base,
                book,
                samples,
                sample,
                line,
                &posting.id,
                &posting.when,
            )?;
            set(table, &mut entry, "_RECORDERTREF", &recorder)?;
            for (side, rows) in sides.iter_mut().enumerate() {
                for row in rows.iter_mut() {
                    set(book.dims, row, "_RECORDERTREF", &recorder)?;
                }
                self.account_totals(base, tables, book, &entry, side, rows, line, &mut totals)?;
            }
            inserts.extend(sides.into_iter().flatten().map(|r| (book.dims, r)));
            inserts.push((table, entry));
        }

        self.registers(base, tables, &posting, &mut inserts, &mut totals)?;
        let services = self.services(base, tables, &posting, &mut inserts)?;

        // межа підсумків: раніші дати потребували б зміни місячних залишків
        let balances = totals
            .iter()
            .find(|t| t.table.starts_with("_ACCRGAT") || !t.table.starts_with("_ACCUMRGTN"))
            .and_then(|t| find(&t.table));
        if let Some(balances) = balances {
            let at = balances
                .field("_PERIOD")
                .map(|i| balances.fields[i].offset)
                .ok_or_else(|| refuse("немає періоду підсумків"))?;
            let mut boundary = [0; 7];
            self.scan(balances, &mut |_, r| {
                let period: [u8; 7] = r[at..at + 7].try_into().unwrap_or(CURRENT);
                if period != CURRENT {
                    boundary = boundary.max(period);
                }
            })?;
            if posting.when < boundary {
                return Err(refuse("дата раніша за межу підсумків"));
            }
        }

        // пошук рядків підсумків — ще до першого запису
        let mut changed = self.apply_totals(tables, &totals, &mut inserts)?;
        changed.extend(services);

        let rows = inserts.len();
        if rows == 0 {
            return Err(refuse("в Oblik немає рухів документа"));
        }
        for (table, row) in &inserts {
            self.can_insert(table, row)?;
        }
        for (table, row) in inserts {
            self.insert_record(table, &row)?;
        }
        for (table, i, row) in changed {
            self.rewrite(table, i, &row)?;
        }
        set(document, &mut record, "_POSTED", &[1])?;
        self.next_version(document, &mut record)?;
        self.rewrite(document, position, &record)?;
        for table in tables
            .iter()
            .filter(|t| t.name.starts_with("_DOCUMENTJOURNAL"))
        {
            let mut journal = Vec::new();
            self.scan(table, &mut |i, r| {
                if value(table, r, "_DOCUMENTRREF") == Some(&posting.id[..]) {
                    journal.push((i, r.to_vec()));
                }
            })?;
            for (i, mut row) in journal {
                set(table, &mut row, "_POSTED", &[1])?;
                self.rewrite(table, i, &row)?;
            }
        }
        Ok(rows)
    }

    /// Нові значення наявних рядків підсумків; рядки, яких ще немає, дописуються в `fresh`.
    fn apply_totals<'a>(
        &mut self,
        tables: &'a [Table],
        totals: &[Total],
        fresh: &mut Rows<'a>,
    ) -> io::Result<Vec<(&'a Table, u64, Vec<u8>)>> {
        let mut changed = Vec::new();
        for total in totals {
            let table = tables
                .iter()
                .find(|t| t.name == total.table)
                .ok_or_else(|| refuse("немає таблиці підсумків"))?;
            let mut found = None;
            let mut any = None;
            self.scan(table, &mut |i, r| {
                if total
                    .keys
                    .iter()
                    .all(|(name, key)| same(value(table, r, name), key))
                {
                    found = Some((i, r.to_vec()));
                }
                any.get_or_insert_with(|| r.to_vec());
            })?;
            match found {
                Some((i, mut row)) => {
                    for (name, delta) in &total.deltas {
                        let sum = numeric(table, &row, name)? + delta;
                        put_number(table, &mut row, name, sum)?;
                    }
                    changed.push((table, i, row));
                }
                None => {
                    let mut row = any.ok_or_else(|| refuse("таблиця підсумків порожня"))?;
                    // суми й обороти чужого рядка не переносяться
                    clear_amounts(table, &mut row)?;
                    for (name, key) in &total.keys {
                        // у підсумках поле може мати позначку NULL, якої немає в русі, і навпаки
                        let field = table
                            .field(name)
                            .ok_or_else(|| refuse("немає поля підсумків"))?;
                        let key = fitted(key, table.fields[field].size());
                        set(table, &mut row, name, &key)?;
                    }
                    for (name, delta) in &total.deltas {
                        put_number(table, &mut row, name, *delta)?;
                    }
                    fresh.push((table, row));
                }
            }
        }
        Ok(changed)
    }

    /// Регістри накопичення (з оборотами), відомостей та розрахунку, рухи яких Oblik
    /// записав для документа.
    fn registers<'a>(
        &mut self,
        base: &Connection,
        tables: &'a [Table],
        posting: &Posting,
        inserts: &mut Rows<'a>,
        totals: &mut Vec<Total>,
    ) -> io::Result<()> {
        let mut registers = sources(base, "AccumRg[0-9]*")?;
        registers.extend(sources(base, "InfoRg[0-9]*")?);
        registers.extend(sources(base, "CRg[0-9]*")?);
        for names in registers {
            if primary_fields(&names).is_some() {
                continue;
            }
            // підсумки мають лише регістри накопичення
            let turnovers = names.target.starts_with("_ACCUMRG");
            let Some(position) = names.columns.iter().position(|c| c.name == "Recorder") else {
                continue;
            };
            let mut query = base
                .prepare(&format!(
                    "SELECT * FROM t{} WHERE c{position} = ?1",
                    names.id
                ))
                .map_err(sql)?;
            let mut found = query.query([&posting.own]).map_err(sql)?;
            let mut movements = Vec::new();
            while let Some(r) = found.next().map_err(sql)? {
                let mut row = BTreeMap::new();
                for (i, column) in names.columns.iter().enumerate() {
                    // реєстратор пишеться окремо
                    if column.name == "Recorder" {
                        continue;
                    }
                    row.insert(
                        column.name.clone(),
                        (column.field.clone(), r.get::<_, Value>(i).map_err(sql)?),
                    );
                }
                movements.push(row);
            }
            if movements.is_empty() {
                continue;
            }
            let table = tables
                .iter()
                .find(|t| t.name == names.target)
                .ok_or_else(|| refuse("немає регістру"))?;
            // зразок — найсвіжіший рух документа того самого виду
            let kind = posting.kind.to_be_bytes();
            let mut sample: Option<Vec<u8>> = None;
            self.scan(table, &mut |_, r| {
                if value(table, r, "_RECORDERTREF") == Some(&kind[..])
                    && sample
                        .as_ref()
                        .is_none_or(|s| value(table, s, "_PERIOD") <= value(table, r, "_PERIOD"))
                {
                    sample = Some(r.to_vec());
                }
            })?;
            let sample = sample.ok_or_else(|| refuse("такий вид ще не писав у цей регістр"))?;
            for movement in movements {
                let mut row = sample.clone();
                set(table, &mut row, "_PERIOD", &posting.when)?;
                set(table, &mut row, "_RECORDERRREF", &posting.id)?;
                set(
                    table,
                    &mut row,
                    "_RECORDERTREF",
                    &posting.kind.to_be_bytes(),
                )?;
                self.overlay_row(base, table, &mut row, &movement)?;
                // «вид номер»: вид лишається зі зразка, номер — цього ордера
                if let Ok(name) = field(&names, "НомерПлатежногоДокумента")
                {
                    let was = text_of(table, &sample, &name);
                    if let Some((kind, _)) = was.rsplit_once(' ') {
                        if !posting.order.is_empty() {
                            let text = format!("{kind} {}", posting.order);
                            put_text(table, &mut row, &name, &text)?;
                        }
                    }
                }
                if turnovers {
                    if let Some(total) = movement_total(tables, table, &row, 1)? {
                        add(totals, total);
                    }
                }
                inserts.push((table, row));
            }
        }
        Ok(())
    }

    /// Службові рухи (послідовність проведення, касова книга) за зразком останнього
    /// проведеного документа того самого виду.
    fn services<'a>(
        &mut self,
        base: &Connection,
        tables: &'a [Table],
        posting: &Posting,
        inserts: &mut Rows<'a>,
    ) -> io::Result<Updates<'a>> {
        let mut updates = Vec::new();
        let kind = posting.kind.to_be_bytes();
        for table in tables
            .iter()
            .filter(|t| t.name.starts_with("_SEQ") && t.field("_RECORDERRREF").is_some())
        {
            let mut sample: Option<Vec<u8>> = None;
            let mut existing = None;
            let mut ambiguous = false;
            self.scan(table, &mut |i, r| {
                if value(table, r, "_RECORDERRREF") == Some(&posting.id[..]) {
                    if value(table, r, "_RECORDERTREF") != Some(&kind[..]) || existing.is_some() {
                        ambiguous = true;
                    }
                    existing = Some((i, r.to_vec()));
                }
                if value(table, r, "_RECORDERTREF") == Some(&kind[..])
                    && sample
                        .as_ref()
                        .is_none_or(|s| value(table, s, "_PERIOD") < value(table, r, "_PERIOD"))
                {
                    sample = Some(r.to_vec());
                }
            })?;
            if ambiguous {
                return Err(refuse("неоднозначний службовий запис"));
            }
            if let Some(mut row) = existing.as_ref().map(|(_, r)| r.clone()).or(sample) {
                let period = sequence_time(get(table, &row, "_PERIOD")?, posting.when);
                set(table, &mut row, "_PERIOD", &period)?;
                set(table, &mut row, "_RECORDERRREF", &posting.id)?;
                stage_service(table, existing, row, inserts, &mut updates)?;
            }
        }
        // дані первинного документа (зокрема касова книга): як у зразка того самого виду
        for names in sources(base, "InfoRg[0-9]*")? {
            let Some([document, number, date, registered, registrar]) = primary_fields(&names)
            else {
                continue;
            };
            let Some(table) = tables.iter().find(|t| t.name == names.target) else {
                continue;
            };
            let reference = format!("{document}_RRREF");
            let type_ref = format!("{document}_RTREF");
            let mut sample: Option<Vec<u8>> = None;
            let mut existing = None;
            let mut ambiguous = false;
            self.scan(table, &mut |i, r| {
                if value(table, r, &reference) == Some(&posting.id[..]) {
                    if value(table, r, &type_ref) != Some(&kind[..]) || existing.is_some() {
                        ambiguous = true;
                    }
                    existing = Some((i, r.to_vec()));
                }
                if value(table, r, &type_ref) == Some(&kind[..])
                    && sample
                        .as_ref()
                        .is_none_or(|s| value(table, s, &date) < value(table, r, &date))
                {
                    sample = Some(r.to_vec());
                }
            })?;
            if ambiguous {
                return Err(refuse("неоднозначний службовий запис"));
            }
            if let Some(mut row) = existing.as_ref().map(|(_, r)| r.clone()).or(sample) {
                set(table, &mut row, &format!("{document}_RRREF"), &posting.id)?;
                // дані первинного документа: вхідні з самого документа, інакше його номер
                let (primary, when) = match &posting.incoming {
                    Some((number, date)) => (number.clone(), *date),
                    None => (
                        primary_number(&posting.order, &posting.number),
                        posting.when,
                    ),
                };
                put_text(table, &mut row, &number, &primary)?;
                set(table, &mut row, &date, &when)?;
                set(table, &mut row, &registered, &posting.when)?;
                put_text(table, &mut row, &registrar, &posting.number)?;
                stage_service(table, existing, row, inserts, &mut updates)?;
            }
        }
        Ok(updates)
    }
}

#[cfg(test)]
#[path = "cd_post_tests.rs"]
mod tests;
