//! Проведення грошового документа прямо в КОПІЇ файла `.1CD`: проводки з аналітикою,
//! підсумки рахунків, книга доходів з місячним підсумком, службові регістри, ознака
//! «проведений». Структуру рухів задає проведений документ-зразок, суми й значення
//! аналітики — проводки Oblik. Усе незнайоме відхиляється до першого запису.
use super::clone::{number_text, refuse, set, value};
use super::export::{hex_bytes, source_of, sql, stored, table_number};
use super::{encode_number, encode_text, number, Database, Table};
use oblik_storage::rusqlite::Connection;
use std::collections::BTreeMap;
use std::io;

/// Позначка поточних підсумків: період, до якого входять усі рухи.
const CURRENT: [u8; 7] = [0x39, 0x99, 0x11, 0x01, 0, 0, 0];

/// Внесок значення аналітики в контрольне число сторони проводки.
fn part(table: &[u8], reference: &[u8]) -> u32 {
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

struct Line {
    line: i64,
    accounts: [[u8; 16]; 2],
    amount: i64,
    note: String,
    /// (сторона, вид) → значення
    dims: BTreeMap<(i64, [u8; 16]), Vec<u8>>,
}

/// Зміна суми в рядку підсумків: чим його знайти й що додати.
struct Total {
    table: String,
    keys: Vec<(String, Vec<u8>)>,
    resource: String,
    delta: i64,
}

fn add(totals: &mut Vec<Total>, new: Total) {
    match totals
        .iter_mut()
        .find(|t| t.table == new.table && t.keys == new.keys)
    {
        Some(t) => t.delta += new.delta,
        None => totals.push(new),
    }
}

/// Документ, який проводиться.
struct Posting {
    own: Vec<u8>,
    id: [u8; 16],
    source: [u8; 16],
    when: [u8; 7],
    number: String,
    order: String,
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

    /// Проводить усі перенесені з Oblik непроведені документи.
    pub fn post_documents(&mut self, base: &Connection) -> io::Result<Vec<(String, String)>> {
        let mut query = base
            .prepare("SELECT id, input FROM own_doc ORDER BY saved, rowid")
            .map_err(sql)?;
        let own: Vec<(Vec<u8>, String)> = query
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(sql)?
            .collect::<Result<_, _>>()
            .map_err(sql)?;
        let tables = self.tables()?;
        Ok(own
            .into_iter()
            .map(|(id, input)| {
                let name = id.iter().take(4).map(|b| format!("{b:02x}")).collect();
                let result = match self.post(base, &tables, &id, &source_of(&input)) {
                    Ok(rows) => format!("проведено, нових рядків руху {rows}"),
                    Err(e) => format!("пропущено — {e}"),
                };
                (name, result)
            })
            .collect())
    }

    fn lines(&mut self, base: &Connection, id: &[u8]) -> io::Result<Vec<Line>> {
        let reference = |v: Option<Vec<u8>>| v.and_then(|v| stored(&v)).unwrap_or([0; 16]);
        let mut query = base
            .prepare(
                "SELECT line, dt, ct, amount, ifnull(note, ''),
                        qty_dt IS NOT NULL OR qty_ct IS NOT NULL
                 FROM entry WHERE doc = ?1 AND active = 1 ORDER BY line",
            )
            .map_err(sql)?;
        let mut rows = query.query([id]).map_err(sql)?;
        let mut lines = Vec::new();
        while let Some(r) = rows.next().map_err(sql)? {
            if r.get::<_, bool>(5).map_err(sql)? {
                return Err(refuse("проводки з кількістю ще не вміємо"));
            }
            lines.push(Line {
                line: r.get(0).map_err(sql)?,
                accounts: [
                    reference(r.get(1).map_err(sql)?),
                    reference(r.get(2).map_err(sql)?),
                ],
                amount: r.get(3).map_err(sql)?,
                note: r.get(4).map_err(sql)?,
                dims: BTreeMap::new(),
            });
        }
        let mut query = base
            .prepare("SELECT line, side, kind, value FROM entry_dim WHERE doc = ?1")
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

    /// Види аналітики рахунку по порядку та ознака «лише обороти».
    fn kinds(&mut self, tables: &[Table], account: &[u8]) -> io::Result<Vec<([u8; 16], bool)>> {
        let mut found = BTreeMap::new();
        for table in tables
            .iter()
            .filter(|t| t.name.starts_with("_ACC") && t.name.contains("_EXTDIM"))
        {
            let Some(owner) = table
                .fields
                .iter()
                .map(|f| f.name.clone())
                .find(|n| n.starts_with("_ACC") && n.ends_with("_IDRREF"))
            else {
                continue;
            };
            for row in self.matching(table, &owner, account)? {
                let kind: [u8; 16] = get(table, &row, "_DIMKINDRREF")?
                    .try_into()
                    .map_err(|_| refuse("незрозумілий вид аналітики"))?;
                let turnover = get(table, &row, "_TURNOVERONLY")?.last() != Some(&0);
                found.insert(numeric(table, &row, "_LINENO")?, (kind, turnover));
            }
        }
        Ok(found.into_values().collect())
    }

    fn post(
        &mut self,
        base: &Connection,
        tables: &[Table],
        own: &[u8],
        source: &str,
    ) -> io::Result<usize> {
        let id = stored(own).ok_or_else(|| refuse("неправильне посилання"))?;
        let kind = table_number(base, own).ok_or_else(|| refuse("вид документа невідомий"))?;
        let name = format!("_DOCUMENT{kind}");
        let find = |n: &str| tables.iter().find(|t| t.name == n);
        let document = find(&name).ok_or_else(|| refuse("такої таблиці немає"))?;
        let source = hex_bytes(source)
            .and_then(|b| stored(&b))
            .ok_or_else(|| refuse("немає документа-зразка"))?;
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
        let posting = Posting {
            own: own.to_vec(),
            id,
            source,
            when: get(document, &record, "_DATE_TIME")?
                .try_into()
                .map_err(|_| refuse("незрозуміла дата"))?,
            number: number_text(document, &record),
            // номер касового ордера
            order: text_of(document, &record, "_FLD4599"),
        };
        let lines = self.lines(base, own)?;
        if lines.is_empty() {
            return Err(refuse("в Oblik немає проводок"));
        }

        // зразок: проводки й аналітика проведеного документа
        let book = tables
            .iter()
            .find(|t| t.name.starts_with("_ACCRG") && t.field("_ACCOUNTDTRREF").is_some())
            .ok_or_else(|| refuse("немає регістру бухгалтерії"))?;
        let dims = tables
            .iter()
            .find(|t| t.name.starts_with("_ACCRGED") && t.field("_CORRESPOND").is_some())
            .ok_or_else(|| refuse("немає аналітики проводок"))?;
        let samples = self.matching(book, "_RECORDERRREF", &source)?;
        let sample_dims = self.matching(dims, "_RECORDERRREF", &source)?;
        if samples.is_empty() {
            return Err(refuse("зразок не проведений"));
        }
        let mut inserts: Vec<(&Table, Vec<u8>)> = Vec::new();
        let mut totals: Vec<Total> = Vec::new();
        for (n, line) in lines.iter().enumerate() {
            let sample = samples
                .iter()
                .find(|s| {
                    value(book, s, "_ACCOUNTDTRREF") == Some(&line.accounts[0][..])
                        && value(book, s, "_ACCOUNTCTRREF") == Some(&line.accounts[1][..])
                })
                .ok_or_else(|| refuse("у зразка немає проводки з такими рахунками"))?;
            for name in ["_FLD8296DT", "_FLD8296CT", "_FLD6995DT", "_FLD6995CT"] {
                if book.field(name).is_some() && numeric(book, sample, name)? != 0 {
                    return Err(refuse("податкові суми й кількість ще не вміємо"));
                }
            }
            let line_number = n as i64 + 1;
            let mut entry = sample.clone();
            set(book, &mut entry, "_PERIOD", &posting.when)?;
            set(book, &mut entry, "_RECORDERRREF", &id)?;
            put_number(book, &mut entry, "_LINENO", line_number)?;
            put_number(book, &mut entry, "_FLD6993", line.amount)?;
            put_text(book, &mut entry, "_FLD6996", &line.note)?;
            let sample_line = get(book, sample, "_LINENO")?.to_vec();
            for (side, suffix) in [(0i64, "DT"), (1, "CT")] {
                let account = line.accounts[side as usize];
                let mut side_rows: Vec<Vec<u8>> = sample_dims
                    .iter()
                    .filter(|d| {
                        value(dims, d, "_LINENO") == Some(&sample_line[..])
                            && value(dims, d, "_CORRESPOND") == Some(&[0x10 | side as u8][..])
                    })
                    .cloned()
                    .collect();
                side_rows
                    .sort_by(|a, b| value(dims, a, "_KINDRREF").cmp(&value(dims, b, "_KINDRREF")));
                let mut changes = Vec::new();
                for row in &mut side_rows {
                    let kind: [u8; 16] = get(dims, row, "_KINDRREF")?
                        .try_into()
                        .map_err(|_| refuse("незрозумілий вид аналітики"))?;
                    let was = part(
                        get(dims, row, "_VALUE_RTREF")?,
                        get(dims, row, "_VALUE_RRREF")?,
                    );
                    if let Some(new) = line.dims.get(&(side, kind)) {
                        let reference =
                            stored(new).ok_or_else(|| refuse("аналітика не є посиланням"))?;
                        set(dims, row, "_VALUE_RRREF", &reference)?;
                        if let Some(table) = table_number(base, new) {
                            set(dims, row, "_VALUE_RTREF", &table.to_be_bytes())?;
                        }
                    }
                    let now = part(
                        get(dims, row, "_VALUE_RTREF")?,
                        get(dims, row, "_VALUE_RRREF")?,
                    );
                    changes.push((was, now));
                    set(dims, row, "_PERIOD", &posting.when)?;
                    set(dims, row, "_RECORDERRREF", &id)?;
                    put_number(dims, row, "_LINENO", line_number)?;
                }
                let hash = format!("_EDHASH{suffix}");
                let new = rehash(numeric(book, sample, &hash)?, &changes);
                put_number(book, &mut entry, &hash, new)?;

                // підсумки: разом по рахунку та в розрізі аналітики
                let sign = if side == 0 { 1 } else { -1 };
                let kinds = self.kinds(tables, &account)?;
                if kinds.len() != side_rows.len() {
                    return Err(refuse("аналітика зразка не збігається з планом рахунків"));
                }
                let mut keys = vec![
                    ("_ACCOUNTRREF".to_string(), account.to_vec()),
                    ("_PERIOD".to_string(), CURRENT.to_vec()),
                    (
                        "_FLD6991RREF".to_string(),
                        get(book, sample, "_FLD6991RREF")?.to_vec(),
                    ),
                ];
                for field in ["_FLD6992", "_FLD8295"] {
                    let from = get(book, sample, &format!("{field}{suffix}RREF"))?;
                    keys.push((format!("{field}RREF"), from.to_vec()));
                }
                let mut levels = vec![0];
                if !kinds.is_empty() {
                    levels.push(kinds.len());
                }
                for level in levels {
                    let table = tables
                        .iter()
                        .find(|t| t.name.starts_with(&format!("_ACCRGAT{level}")))
                        .ok_or_else(|| refuse("немає таблиці підсумків"))?;
                    let mut keys = keys.clone();
                    for (i, (kind, turnover)) in kinds.iter().enumerate().take(level) {
                        let dim = side_rows
                            .iter()
                            .find(|r| value(dims, r, "_KINDRREF") == Some(&kind[..]))
                            .ok_or_else(|| refuse("немає значення виду аналітики"))?;
                        for piece in ["TYPE", "RTREF", "RRREF"] {
                            let name = format!("_VALUE{}_{piece}", i + 1);
                            let field = table
                                .field(&name)
                                .ok_or_else(|| refuse("немає поля підсумків"))?;
                            let size = table.fields[field].size();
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
                    keys.retain(|(name, _)| table.field(name).is_some());
                    add(
                        &mut totals,
                        Total {
                            table: table.name.clone(),
                            keys,
                            resource: "_FLD6993".to_string(),
                            delta: sign * line.amount,
                        },
                    );
                }
                inserts.extend(side_rows.into_iter().map(|row| (dims, row)));
            }
            inserts.push((book, entry));
        }

        self.other_movements(base, tables, &posting, &mut inserts, &mut totals)?;

        // межа підсумків: раніші дати потребували б зміни місячних залишків
        let balances = totals
            .iter()
            .find(|t| t.table.starts_with("_ACCRGAT"))
            .and_then(|t| find(&t.table))
            .ok_or_else(|| refuse("немає таблиці підсумків"))?;
        let field = balances
            .field("_PERIOD")
            .ok_or_else(|| refuse("немає періоду підсумків"))?;
        let at = balances.fields[field].offset;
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

        // пошук рядків підсумків — ще до першого запису
        let mut changed: Vec<(&Table, u64, Vec<u8>)> = Vec::new();
        for total in &totals {
            let table = find(&total.table).ok_or_else(|| refuse("немає таблиці підсумків"))?;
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
                    let sum = numeric(table, &row, &total.resource)? + total.delta;
                    put_number(table, &mut row, &total.resource, sum)?;
                    changed.push((table, i, row));
                }
                None => {
                    let mut row = any.ok_or_else(|| refuse("таблиця підсумків порожня"))?;
                    for (name, key) in &total.keys {
                        set(table, &mut row, name, key)?;
                    }
                    put_number(table, &mut row, &total.resource, total.delta)?;
                    inserts.push((table, row));
                }
            }
        }

        let rows = inserts.len();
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
                if value(table, r, "_DOCUMENTRREF") == Some(&id[..]) {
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

    /// Книга доходів, послідовність проведення та номери касової книги.
    fn other_movements<'a>(
        &mut self,
        base: &Connection,
        tables: &'a [Table],
        posting: &Posting,
        inserts: &mut Vec<(&'a Table, Vec<u8>)>,
        totals: &mut Vec<Total>,
    ) -> io::Result<()> {
        let mut month = posting.when;
        month[3] = 1;
        month[4..].fill(0);
        for table in tables {
            let accumulation = table.name.starts_with("_ACCUMRG")
                && !table.name.starts_with("_ACCUMRGT")
                && table.field("_RECORDERRREF").is_some();
            let sequence = table.name.starts_with("_SEQ") && table.field("_RECORDERRREF").is_some();
            // номери аркушів касової книги
            let cash =
                table.name.starts_with("_INFORG") && table.field("_FLD10554_RRREF").is_some();
            if accumulation || sequence {
                let samples = self.matching(table, "_RECORDERRREF", &posting.source)?;
                for (n, mut row) in samples.into_iter().enumerate() {
                    set(table, &mut row, "_PERIOD", &posting.when)?;
                    set(table, &mut row, "_RECORDERRREF", &posting.id)?;
                    if accumulation {
                        if table.field("_FLD6711").is_none() {
                            return Err(refuse("такий регістр накопичення ще не вміємо"));
                        }
                        let amount = self.income(base, &posting.own, n)?;
                        put_number(table, &mut row, "_FLD6711", amount)?;
                        // «вид номер»: вид лишається зі зразка, номер — цього ордера
                        let sample = text_of(table, &row, "_FLD6712");
                        if let Some((kind, _)) = sample.rsplit_once(' ') {
                            if !posting.order.is_empty() {
                                let text = format!("{kind} {}", posting.order);
                                put_text(table, &mut row, "_FLD6712", &text)?;
                            }
                        }
                        let turnovers = tables
                            .iter()
                            .find(|t| {
                                t.name.starts_with("_ACCUMRGT")
                                    && t.field("_FLD6711").is_some()
                                    && t.field("_FLD6710RREF").is_some()
                            })
                            .ok_or_else(|| refuse("немає підсумків регістру"))?;
                        let mut keys = vec![("_PERIOD".to_string(), month.to_vec())];
                        for name in ["_FLD6709RREF", "_FLD6710RREF"] {
                            keys.push((name.to_string(), get(table, &row, name)?.to_vec()));
                        }
                        add(
                            totals,
                            Total {
                                table: turnovers.name.clone(),
                                keys,
                                resource: "_FLD6711".to_string(),
                                delta: amount,
                            },
                        );
                    }
                    inserts.push((table, row));
                }
            } else if cash {
                for mut row in self.matching(table, "_FLD10554_RRREF", &posting.source)? {
                    set(table, &mut row, "_FLD10554_RRREF", &posting.id)?;
                    put_text(table, &mut row, "_FLD10555", &posting.order)?;
                    set(table, &mut row, "_FLD10556", &posting.when)?;
                    set(table, &mut row, "_FLD10557", &posting.when)?;
                    put_text(table, &mut row, "_FLD10558", &posting.number)?;
                    inserts.push((table, row));
                }
            }
        }
        Ok(())
    }

    /// Сума рядка книги доходів із бази Oblik.
    fn income(&mut self, base: &Connection, own: &[u8], line: usize) -> io::Result<i64> {
        let table: i64 = base
            .query_row(
                "SELECT id FROM src_table WHERE sql_name = 'AccumRg6708'",
                [],
                |r| r.get(0),
            )
            .map_err(sql)?;
        let column = |name: &str| -> io::Result<i64> {
            base.query_row(
                "SELECT pos FROM src_column WHERE table_id = ?1 AND name = ?2",
                (table, name),
                |r| r.get(0),
            )
            .map_err(sql)
        };
        base.query_row(
            &format!(
                "SELECT c{} FROM t{table} WHERE c{} = ?1 ORDER BY c{} LIMIT 1 OFFSET ?2",
                column("Сумма")?,
                column("Recorder")?,
                column("LineNo")?
            ),
            (own, line as i64),
            |r| r.get(0),
        )
        .map_err(|_| refuse("в Oblik немає рядка книги доходів"))
    }
}

#[cfg(test)]
#[path = "cd_post_tests.rs"]
mod tests;
