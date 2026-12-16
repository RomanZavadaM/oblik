//! Читання файлової бази `.1CD` (формат 8.2.14, сторінки по 4 КіБ). Запис доступний через open_rw або open_current.
use crate::events::broken;
use crate::rows::{Cell, Kind};
use std::collections::HashMap;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;

pub const SIGNATURE: &[u8; 8] = b"1CDBMSV8";
const OBJECT: &[u8; 8] = b"1CDBOBV8";
const PAGE: usize = 4096;
/// Блок таблиці BLOB: наступний, довжина, дані.
const CHUNK: usize = 256;

/// Об'єкт файла: довжина та номери сторінок із даними.
#[derive(Default)]
pub struct Object {
    pub length: u64,
    pages: Vec<u32>,
}

/// Обробник одного запису таблиці.
pub type Each<'a> = dyn FnMut(&mut Database, &[u8], &Object) -> io::Result<()> + 'a;

pub struct Database {
    file: File,
    pages: u64,
    writable: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FieldType {
    Binary,
    Bool,
    Number,
    Fixed,
    Varying,
    Version,
    Text,
    Image,
    Date,
}

#[derive(Debug, Clone)]
pub struct Field {
    pub name: String,
    pub kind: FieldType,
    nullable: bool,
    length: usize,
    pub precision: u32,
    /// Місце в записі.
    offset: usize,
}

impl Field {
    fn size(&self) -> usize {
        usize::from(self.nullable)
            + match self.kind {
                FieldType::Binary => self.length,
                FieldType::Bool => 1,
                FieldType::Number => (self.length + 2) / 2,
                FieldType::Fixed => self.length * 2,
                FieldType::Varying => self.length * 2 + 2,
                FieldType::Version => 16,
                FieldType::Text | FieldType::Image => 8,
                FieldType::Date => 7,
            }
    }
}

#[derive(Debug, Clone)]
pub struct Table {
    pub name: String,
    pub fields: Vec<Field>,
    record: usize,
    data: u32,
    blob: u32,
    /// Поля, що входять до індексів: їх змінювати без перебудови індексу не можна.
    indexed: Vec<String>,
    /// Об'єкт індексів і поля кожного індексу по порядку.
    index: u32,
    indexes: Vec<Vec<String>>,
}

impl Table {
    pub fn field(&self, name: &str) -> Option<usize> {
        self.fields.iter().position(|f| f.name == name)
    }
}

fn u32_at(data: &[u8], at: usize) -> u32 {
    data.get(at..at + 4)
        .map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

/// Стан вмісту 1CD на початку роботи. Розмір та ID не виявляють зміну поля.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Revision([u8; 32]);

impl Revision {
    // Відбиток належить цьому знімку. Його не переносять зі старої бази.
    pub(crate) fn save(self, base: &oblik_storage::rusqlite::Connection) -> io::Result<()> {
        let sql = "INSERT OR REPLACE INTO settings (key, value)
                   VALUES ('source.1cd.sha256', hex(?1))";
        let value = self.0.as_slice();
        base.execute(sql, [value]).map_err(export::sql)?;
        Ok(())
    }

    fn load(base: &oblik_storage::rusqlite::Connection) -> io::Result<Option<Self>> {
        use oblik_storage::rusqlite::OptionalExtension;
        let sql = "SELECT value FROM settings WHERE key = 'source.1cd.sha256'";
        let value: Option<String> = base
            .query_row(sql, [], |r| r.get(0))
            .optional()
            .map_err(export::sql)?;
        let Some(text) = value else {
            return Ok(None);
        };
        if text.len() != 64 || !text.is_ascii() {
            return Ok(None);
        }
        let mut bytes = [0; 32];
        for (i, byte) in bytes.iter_mut().enumerate() {
            let start = i * 2;
            let Ok(n) = u8::from_str_radix(&text[start..start + 2], 16) else {
                return Ok(None);
            };
            *byte = n;
        }
        Ok(Some(Self(bytes)))
    }
}

impl Database {
    // Дескриптор не закриваємо між перевіркою і записом. На Unix блокування
    // дорадче: стороння програма може його не дотримуватися.
    fn session(path: &Path, write: bool) -> io::Result<Self> {
        let mut options = std::fs::OpenOptions::new();
        options.read(true).write(write);
        #[cfg(windows)]
        std::os::windows::fs::OpenOptionsExt::share_mode(&mut options, 0);
        let file = options.open(path)?;
        #[cfg(not(windows))]
        file.try_lock().map_err(io::Error::from)?;
        Self::open_file(file)
    }

    pub(crate) fn revision(&mut self) -> io::Result<Revision> {
        use sha2::{Digest, Sha256};
        let mut hash = Sha256::new();
        let mut buffer = vec![0; 256 * 1024];
        self.file.rewind()?;
        loop {
            let count = self.file.read(&mut buffer)?;
            if count == 0 {
                break;
            }
            hash.update(&buffer[..count]);
        }
        self.file.rewind()?;
        Ok(Revision(hash.finalize().into()))
    }

    /// Читати з цього ж об’єкта, щоб відбиток відповідав прочитаній копії.
    pub fn open_snapshot(path: &Path) -> io::Result<(Self, Revision)> {
        let mut db = Self::session(path, false)?;
        let revision = db.revision()?;
        Ok((db, revision))
    }

    /// Окремий режим для копій. Без початкового відбитка запис заборонений.
    pub fn open_current(path: &Path, expected: Option<Revision>) -> io::Result<Self> {
        let expected = expected.ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidData, "Немає відбитка джерела.")
        })?;
        let mut db = Self::session(path, true)?;
        if db.revision()? != expected {
            let message = "База змінилася. Повторно відкрийте її.";
            return Err(io::Error::new(io::ErrorKind::InvalidData, message));
        }
        db.enable_write()
    }

    /// Відкриває файл для читання й запису. Лише для копій: оригінал не змінюють.
    pub fn open_rw(path: &Path) -> io::Result<Self> {
        let mut options = std::fs::OpenOptions::new();
        options.read(true).write(true);
        // під Windows — лише коли ніхто інший не пише у файл (відкрита 1С пише); читати можна
        #[cfg(windows)]
        std::os::windows::fs::OpenOptionsExt::share_mode(&mut options, 1);
        let file = options
            .open(path)
            .map_err(|e| io::Error::new(e.kind(), format!("Файл зайнятий або недоступний: {e}")))?;
        Self::open_file(file)?.enable_write()
    }

    fn enable_write(mut self) -> io::Result<Self> {
        let header = self.page(0)?;
        if !self.file.metadata()?.len().is_multiple_of(PAGE as u64)
            || u64::from(u32_at(&header, 12)) != self.pages
        {
            return Err(broken("Кількість сторінок не відповідає розміру файла."));
        }
        self.writable = true;
        Ok(self)
    }

    pub fn open(path: &Path) -> io::Result<Self> {
        Self::open_file(File::open(path)?)
    }

    fn open_file(mut file: File) -> io::Result<Self> {
        let size = file.metadata()?.len();
        let mut header = [0; 16];
        file.read_exact(&mut header)?;
        if &header[..8] != SIGNATURE {
            return Err(broken("це не файлова база 1С"));
        }
        if header[8..12] != [8, 2, 14, 0] {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                format!(
                    "Формат файлової бази {}.{}.{} ще не підтримується (лише 8.2.14).",
                    header[8], header[9], header[10]
                ),
            ));
        }
        Ok(Database {
            file,
            pages: size / PAGE as u64,
            writable: false,
        })
    }

    fn page(&mut self, number: u32) -> io::Result<[u8; PAGE]> {
        if u64::from(number) >= self.pages {
            return Err(broken("посилання за межі файла"));
        }
        self.file
            .seek(SeekFrom::Start(u64::from(number) * PAGE as u64))?;
        let mut out = [0; PAGE];
        self.file.read_exact(&mut out)?;
        Ok(out)
    }

    pub fn object(&mut self, number: u32) -> io::Result<Object> {
        let head = self.page(number)?;
        if &head[..8] != OBJECT {
            return Err(broken("пошкоджений об'єкт"));
        }
        let length = u64::from(u32_at(&head, 8));
        let need = length.div_ceil(PAGE as u64) as usize;
        if need as u64 > self.pages {
            return Err(broken("об'єкт довший за файл"));
        }
        let mut pages = Vec::with_capacity(need);
        let mut at = 24;
        while pages.len() < need && at < PAGE {
            let table = self.page(u32_at(&head, at))?;
            let count = (u32_at(&table, 0) as usize).min(PAGE / 4 - 1);
            for i in 0..count.min(need - pages.len()) {
                let page = u32_at(&table, 4 + i * 4);
                if self.writable && (page < 3 || u64::from(page) >= self.pages) {
                    return Err(broken("посилання за межі файла"));
                }
                pages.push(page);
            }
            at += 4;
        }
        if pages.len() < need {
            return Err(broken("неповний об'єкт"));
        }
        Ok(Object { length, pages })
    }

    /// Читає `out.len()` байтів об'єкта, починаючи з `offset`.
    fn read(&mut self, object: &Object, mut offset: u64, out: &mut [u8]) -> io::Result<()> {
        if offset + out.len() as u64 > object.length {
            return Err(broken("читання за межами об'єкта"));
        }
        let mut done = 0;
        while done < out.len() {
            let index = (offset / PAGE as u64) as usize;
            let inside = (offset % PAGE as u64) as usize;
            let take = (PAGE - inside).min(out.len() - done);
            // сусідні сторінки читаються за один раз
            let mut last = index;
            let mut span = take;
            while done + span < out.len()
                && last + 1 < object.pages.len()
                && object.pages[last + 1] == object.pages[last] + 1
            {
                last += 1;
                span += PAGE.min(out.len() - done - span);
            }
            if u64::from(object.pages[last]) >= self.pages {
                return Err(broken("посилання за межі файла"));
            }
            self.file.seek(SeekFrom::Start(
                u64::from(object.pages[index]) * PAGE as u64 + inside as u64,
            ))?;
            self.file.read_exact(&mut out[done..done + span])?;
            done += span;
            offset += span as u64;
        }
        Ok(())
    }

    /// Записує `data` в об'єкт, починаючи з `offset`; довжину об'єкта не змінює.
    fn write(&mut self, object: &Object, mut offset: u64, data: &[u8]) -> io::Result<()> {
        if !self.writable {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "файл відкрито лише для читання",
            ));
        }
        if offset + data.len() as u64 > object.length {
            return Err(broken("запис за межами об'єкта"));
        }
        let mut done = 0;
        while done < data.len() {
            let index = (offset / PAGE as u64) as usize;
            let inside = (offset % PAGE as u64) as usize;
            let take = (PAGE - inside).min(data.len() - done);
            let page = *object
                .pages
                .get(index)
                .ok_or_else(|| broken("немає сторінки"))?;
            if u64::from(page) >= self.pages {
                return Err(broken("посилання за межі файла"));
            }
            self.file.seek(SeekFrom::Start(
                u64::from(page) * PAGE as u64 + inside as u64,
            ))?;
            self.file.write_all(&data[done..done + take])?;
            done += take;
            offset += take as u64;
        }
        Ok(())
    }

    /// Змінює текстове поле записа, знайденого за ключем: `key_field` дорівнює `key`
    /// (байти, як лежать у файлі). Допускаються лише поля, яких немає в індексах.
    /// Повертає, чи запис знайдено. Інші байти файла не міняються.
    pub fn patch(
        &mut self,
        table: &Table,
        key: (&str, &[u8]),
        (field, text): (&str, &str),
    ) -> io::Result<bool> {
        self.patch_with(table, key, field, |f| encode_text(f, text))
    }

    /// Те саме для числового поля; `value` — число з урахуванням розрядності поля
    /// (сума 25,50 при двох знаках — 2550).
    pub fn patch_number(
        &mut self,
        table: &Table,
        key: (&str, &[u8]),
        (field, value): (&str, i64),
    ) -> io::Result<bool> {
        self.patch_with(table, key, field, |f| encode_number(f, value))
    }

    /// Число в записі за складеним ключем (`None` — значення NULL). Пише лише тоді,
    /// коли такий запис рівно один; повертає, скільки записів відповідає ключу.
    pub fn patch_number_unique(
        &mut self,
        table: &Table,
        keys: &[(&str, Option<&[u8]>)],
        (field, value): (&str, i64),
    ) -> io::Result<usize> {
        let find = |name: &str| table.fields.iter().find(|f| f.name == name);
        let by: Option<Vec<_>> = keys.iter().map(|(n, v)| Some((find(n)?, *v))).collect();
        let (Some(by), Some(target)) = (by, find(field)) else {
            return Err(broken("немає такого поля"));
        };
        if table.indexed.iter().any(|i| i == field) {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "поле входить до індексу: перебудова індексів ще не підтримується",
            ));
        }
        let new = encode_number(target, value)?;
        if table.data == 0 {
            return Ok(0);
        }
        let data = self.object(table.data)?;
        let record = table.record as u64;
        let mut buffer = vec![0; table.record];
        let mut found = Vec::new();
        for n in 0..data.length / record {
            self.read(&data, n * record, &mut buffer)?;
            if buffer[0] == 0 && by.iter().all(|(f, v)| raw(f, &buffer) == *v) {
                found.push(n);
            }
        }
        if let [n] = found[..] {
            self.write(&data, n * record + target.offset as u64, &new)?;
        }
        Ok(found.len())
    }

    fn patch_with(
        &mut self,
        table: &Table,
        (key_field, key): (&str, &[u8]),
        field: &str,
        encode: impl FnOnce(&Field) -> io::Result<Vec<u8>>,
    ) -> io::Result<bool> {
        let find = |name: &str| table.fields.iter().find(|f| f.name == name);
        let (Some(by), Some(target)) = (find(key_field), find(field)) else {
            return Err(broken("немає такого поля"));
        };
        if table.indexed.iter().any(|i| i == field) {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "поле входить до індексу: перебудова індексів ще не підтримується",
            ));
        }
        let new = encode(target)?;
        if table.data == 0 {
            return Ok(false);
        }
        let data = self.object(table.data)?;
        let record = table.record as u64;
        let mut buffer = vec![0; table.record];
        for n in 0..data.length / record {
            self.read(&data, n * record, &mut buffer)?;
            if buffer[0] == 0 && raw(by, &buffer) == Some(key) {
                self.write(&data, n * record + target.offset as u64, &new)?;
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn all(&mut self, number: u32) -> io::Result<Vec<u8>> {
        let object = self.object(number)?;
        if object.length > 64 << 20 {
            return Err(broken("завеликий опис"));
        }
        let mut out = vec![0; object.length as usize];
        self.read(&object, 0, &mut out)?;
        Ok(out)
    }

    /// Тексти описів усіх таблиць як є (для вивчення формату).
    pub fn descriptions(&mut self) -> io::Result<Vec<String>> {
        let root = self.all(2)?;
        let count = u32_at(&root, 32) as usize;
        (0..count.min(root.len().saturating_sub(36) / 4))
            .map(|i| {
                let text = self.all(u32_at(&root, 36 + i * 4))?;
                Ok(if text.get(1) == Some(&0) {
                    let units: Vec<u16> = text
                        .chunks(2)
                        .map(|p| u16::from_le_bytes([p[0], *p.get(1).unwrap_or(&0)]))
                        .collect();
                    String::from_utf16_lossy(&units)
                } else {
                    String::from_utf8_lossy(&text).into_owned()
                })
            })
            .collect()
    }

    /// Описи всіх таблиць бази.
    pub fn tables(&mut self) -> io::Result<Vec<Table>> {
        let root = self.all(2)?;
        let count = u32_at(&root, 32) as usize;
        if count == 0 || count > (root.len().saturating_sub(36)) / 4 {
            return Err(broken("немає переліку таблиць"));
        }
        (0..count)
            .map(|i| {
                let text = self.all(u32_at(&root, 36 + i * 4))?;
                let text = if text.get(1) == Some(&0) {
                    let units: Vec<u16> = text
                        .chunks(2)
                        .map(|p| u16::from_le_bytes([p[0], *p.get(1).unwrap_or(&0)]))
                        .collect();
                    String::from_utf16_lossy(&units)
                } else {
                    String::from_utf8_lossy(&text).into_owned()
                };
                describe(&text).ok_or_else(|| broken("нерозпізнаний опис таблиці"))
            })
            .collect()
    }

    /// Викликає `each` для кожного живого запису таблиці.
    pub fn records(&mut self, table: &Table, each: &mut Each) -> io::Result<()> {
        if table.data == 0 {
            return Ok(());
        }
        let data = self.object(table.data)?;
        let blob = match table.blob {
            0 => Object::default(),
            n => self.object(n)?,
        };
        let record = table.record as u64;
        let total = data.length / record;
        let per_read = ((1 << 20) / table.record).max(1) as u64;
        let mut buffer = Vec::new();
        let mut next = 0;
        while next < total {
            let count = per_read.min(total - next);
            buffer.resize((count * record) as usize, 0);
            self.read(&data, next * record, &mut buffer)?;
            for r in buffer.chunks(table.record) {
                // перший байт: 0 — запис живий
                if r[0] == 0 {
                    each(self, r, &blob)?;
                }
            }
            next += count;
        }
        Ok(())
    }

    /// Вміст поля типу BLOB.
    pub fn blob(&mut self, blob: &Object, value: &[u8]) -> io::Result<Vec<u8>> {
        let mut block = u32_at(value, 0);
        let length = u32_at(value, 4) as usize;
        if length == 0 {
            return Ok(Vec::new());
        }
        if length as u64 > blob.length {
            return Err(broken("значення довше за сховище"));
        }
        let mut out = Vec::with_capacity(length);
        let mut chunk = [0; CHUNK];
        // нульовий блок зарезервований, тож він же означає кінець ланцюжка
        while block != 0 && out.len() < length {
            self.read(blob, u64::from(block) * CHUNK as u64, &mut chunk)?;
            let size = usize::from(u16::from_le_bytes([chunk[4], chunk[5]])).min(CHUNK - 6);
            if size == 0 {
                break;
            }
            out.extend_from_slice(&chunk[6..6 + size]);
            block = u32_at(&chunk, 0);
        }
        if out.len() != length {
            return Err(broken("обірване значення"));
        }
        Ok(out)
    }
}

/// `{"NAME",0,{"Fields",{"F","B",0,16,0,"CS"},…},{"Indexes",…},…,{"Files",d,b,i}}`
fn describe(text: &str) -> Option<Table> {
    use crate::config::{parse, Tree};
    let tree = parse(text)?;
    let list = tree.list();
    let word = |t: &Tree| match t {
        Tree::Quoted(s) | Tree::Atom(s) => Some(s.clone()),
        Tree::List(_) => None,
    };
    let number =
        |t: Option<&Tree>| -> usize { t.and_then(word).and_then(|s| s.parse().ok()).unwrap_or(0) };
    let name = word(list.first()?)?;
    let section = |title: &str| {
        list.iter()
            .map(Tree::list)
            .find(|l| l.first().and_then(word).as_deref() == Some(title))
    };
    let mut fields = Vec::new();
    for f in section("Fields")?.iter().skip(1) {
        let f = f.list();
        let kind = match f.get(1).and_then(word)?.as_str() {
            "B" => FieldType::Binary,
            "L" => FieldType::Bool,
            "N" => FieldType::Number,
            "NC" => FieldType::Fixed,
            "NVC" => FieldType::Varying,
            "RV" => FieldType::Version,
            "NT" => FieldType::Text,
            "I" => FieldType::Image,
            "DT" => FieldType::Date,
            _ => return None,
        };
        let length = number(f.get(3));
        if length > 100_000 {
            return None;
        }
        fields.push(Field {
            name: word(f.first()?)?,
            kind,
            nullable: number(f.get(2)) != 0,
            length,
            precision: number(f.get(4)).min(18) as u32,
            offset: 0,
        });
    }
    // у записі після ознаки вилучення спершу йде версія, далі решта за описом
    let mut offset = 1;
    for version in [true, false] {
        for f in &mut fields {
            if (f.kind == FieldType::Version) == version {
                f.offset = offset;
                offset += f.size();
            }
        }
    }
    let files = section("Files")?;
    let indexes: Vec<Vec<String>> = section("Indexes")
        .map(|indexes| {
            indexes
                .iter()
                .skip(1)
                .map(|index| {
                    index
                        .list()
                        .iter()
                        .skip(2)
                        .filter_map(|f| f.list().first().and_then(word))
                        .collect()
                })
                .collect()
        })
        .unwrap_or_default();
    let indexed = indexes.iter().flatten().cloned().collect();
    Some(Table {
        name,
        record: offset.max(5),
        data: number(files.get(1)) as u32,
        blob: number(files.get(2)) as u32,
        fields,
        indexed,
        index: number(files.get(3)) as u32,
        indexes,
    })
}

/// Число у двійково-десятковому вигляді поля (разом з ознакою NULL): перша тетрада — знак.
fn encode_number(field: &Field, value: i64) -> io::Result<Vec<u8>> {
    if field.kind != FieldType::Number {
        return Err(broken("поле не числове"));
    }
    let digits = format!("{:0width$}", value.unsigned_abs(), width = field.length);
    if digits.len() > field.length {
        return Err(broken("число більше за поле"));
    }
    let text = format!("{}{digits}", u8::from(value >= 0));
    let mut body = vec![0u8; (field.length + 2) / 2];
    for (i, c) in text.bytes().enumerate() {
        body[i / 2] |= (c - b'0') << if i % 2 == 0 { 4 } else { 0 };
    }
    if field.nullable {
        body.insert(0, 1);
    }
    Ok(body)
}

/// Текст у вигляді, в якому поле лежить у записі (разом з ознакою NULL).
fn encode_text(field: &Field, text: &str) -> io::Result<Vec<u8>> {
    let units: Vec<u16> = text.encode_utf16().collect();
    if units.len() > field.length {
        return Err(broken("текст довший за поле"));
    }
    let mut body: Vec<u8> = Vec::new();
    match field.kind {
        FieldType::Varying => body.extend((units.len() as u16).to_le_bytes()),
        FieldType::Fixed if units.len() == field.length => {}
        _ => return Err(broken("поле не підтримує такий запис")),
    }
    body.extend(units.iter().flat_map(|u| u.to_le_bytes()));
    // 1С добиває рядок змінної довжини пробілами, а не нулями: нулі chdbfl вважає пошкодженням
    let end = field.size() - usize::from(field.nullable);
    while body.len() < end {
        body.extend(0x20u16.to_le_bytes());
    }
    if field.nullable {
        body.insert(0, 1);
    }
    Ok(body)
}

/// Значення поля без ознаки NULL; `None` — NULL.
pub fn raw<'a>(field: &Field, record: &'a [u8]) -> Option<&'a [u8]> {
    let all = &record[field.offset..field.offset + field.size()];
    if field.nullable {
        (all[0] != 0).then(|| &all[1..])
    } else {
        Some(all)
    }
}

/// Двійково-десяткове число: перша тетрада — знак (0 від'ємне), далі цифри.
fn number(data: &[u8], digits: usize) -> Option<i64> {
    let nibble = |i: usize| {
        let b = data[i / 2];
        i64::from(if i.is_multiple_of(2) { b >> 4 } else { b & 15 })
    };
    let mut value: i64 = 0;
    for i in 1..=digits {
        value = value.checked_mul(10)?.checked_add(nibble(i))?;
    }
    Some(if nibble(0) == 0 { -value } else { value })
}

fn bcd(b: u8) -> u32 {
    u32::from(b >> 4) * 10 + u32::from(b & 15)
}

fn date(d: &[u8]) -> Option<String> {
    let year = bcd(d[0]) * 100 + bcd(d[1]);
    // 01.01.0001 — порожня дата
    if year <= 1 {
        return None;
    }
    Some(format!(
        "{year:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        bcd(d[2]),
        bcd(d[3]),
        bcd(d[4]),
        bcd(d[5]),
        bcd(d[6])
    ))
}

fn utf16(data: &[u8]) -> String {
    let units: Vec<u16> = data
        .as_chunks::<2>()
        .0
        .iter()
        .map(|p| u16::from_le_bytes(*p))
        .collect();
    String::from_utf16_lossy(&units)
}

fn text(s: String) -> Cell {
    if s.is_empty() {
        Cell::Empty
    } else {
        Cell::Text(s)
    }
}

/// Посилання в тому самому порядку байтів, що й у `.dt`: там друга половина
/// стоїть першою й задом наперед. Так бази з обох джерел збігаються.
fn reference(data: &[u8]) -> Cell {
    let Ok(stored) = <[u8; 16]>::try_from(data) else {
        return Cell::Empty;
    };
    if stored == [0; 16] {
        return Cell::Empty;
    }
    let mut out = [0; 16];
    for i in 0..8 {
        out[i] = stored[15 - i];
        out[8 + i] = stored[i];
    }
    Cell::Ref(out)
}

/// Значення простого поля.
fn value(db: &mut Database, field: &Field, record: &[u8], blob: &Object) -> io::Result<Cell> {
    let Some(data) = raw(field, record) else {
        return Ok(Cell::Empty);
    };
    Ok(match field.kind {
        FieldType::Binary if data.len() == 16 => reference(data),
        FieldType::Binary | FieldType::Version | FieldType::Image => Cell::Empty,
        FieldType::Bool => Cell::Bool(data[0] != 0),
        FieldType::Number => Cell::Num(
            number(data, field.length.min(2 * data.len() - 1))
                .ok_or_else(|| broken("завелике число"))?,
        ),
        FieldType::Fixed => text(utf16(data)),
        FieldType::Varying => {
            let units = usize::from(u16::from_le_bytes([data[0], data[1]]));
            text(utf16(&data[2..2 + (units * 2).min(data.len() - 2)]))
        }
        FieldType::Text => text(utf16(&db.blob(blob, data)?)),
        FieldType::Date => date(data).map_or(Cell::Empty, Cell::Text),
    })
}

/// Колонка в тих самих назвах, що й у вивантаженні `.dt`.
pub struct Column {
    pub name: String,
    pub kind: Option<Kind>,
    pub scale: u32,
    /// Поле з ознакою типу складеного значення.
    mark: Option<usize>,
    /// (код типу, поле); для простої колонки одне поле з кодом 0.
    parts: Vec<(u8, usize)>,
}

const STANDARD: [&str; 38] = [
    "ID",
    "Marked",
    "Date_Time",
    "Number",
    "NumberPrefix",
    "Posted",
    "Code",
    "Description",
    "ParentID",
    "OwnerID",
    "Folder",
    "Period",
    "Recorder",
    "LineNo",
    "Active",
    "AccountDt",
    "AccountCt",
    "Kind",
    "Value",
    "Correspond",
    "OffBalance",
    "OrderField",
    "RecordKind",
    "DimKind",
    "DimIsMetadata",
    "TurnoverOnly",
    "EnumOrder",
    "Document",
    "SentNo",
    "ReceivedNo",
    "CalcKind",
    "BPDateFrom",
    "BPDateTill",
    "Storno",
    "EDHashDt",
    "EDHashCt",
    "BaseCK",
    "LeadingCK",
];

/// `_FLD12RREF` → (`Fld12`, тип посилання).
fn logical(field: &str) -> Option<(String, &'static str)> {
    let name = field.strip_prefix('_')?;
    // суфікси складених і посилальних значень
    let (base, suffix) = [
        "_TYPE", "_RTREF", "_RRREF", "_L", "_N", "_T", "_S", "TREF", "RREF",
    ]
    .iter()
    .find_map(|s| name.strip_suffix(s).map(|b| (b, *s)))
    .unwrap_or((name, ""));
    if let Some(rest) = base.strip_prefix("FLD") {
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        let side = match &rest[digits.len()..] {
            "" => "",
            "DT" => "Dt",
            "CT" => "Ct",
            _ => return None,
        };
        return (!digits.is_empty()).then(|| (format!("Fld{digits}{side}"), suffix));
    }
    if let Some(digits) = base.strip_prefix("LINENO") {
        if digits.chars().all(|c| c.is_ascii_digit()) {
            return Some((format!("LineNo{digits}"), suffix));
        }
    }
    let wanted = if base == "IDR" { "ID" } else { base };
    STANDARD
        .iter()
        .find(|s| s.eq_ignore_ascii_case(wanted))
        .map(|s| (s.to_string(), suffix))
}

impl Column {
    /// Одне поле як є, без перейменування.
    pub fn plain(field: usize) -> Column {
        Column {
            name: String::new(),
            kind: Some(Kind::Any),
            scale: 0,
            mark: None,
            parts: vec![(0, field)],
        }
    }
}

/// Збирає поля `.1CD` у колонки: посилання з номером таблиці та складені типи — в одну.
pub fn columns(table: &Table) -> Vec<Column> {
    let mut out: Vec<Column> = Vec::new();
    let mut at: HashMap<String, usize> = HashMap::new();
    for (i, f) in table.fields.iter().enumerate() {
        // у табличної частини є поле `<таблиця-власник>_IDRREF`
        let owner = table
            .name
            .rsplit_once('_')
            .map(|(head, _)| head)
            .filter(|head| !head.is_empty());
        let (name, suffix) = match owner {
            Some(head) if f.name == format!("{head}_IDRREF") => ("_Owner".to_string(), "RREF"),
            _ => match logical(&f.name) {
                Some(found) => found,
                None => continue,
            },
        };
        let slot = *at.entry(name.clone()).or_insert_with(|| {
            out.push(Column {
                name,
                kind: None,
                scale: 0,
                mark: None,
                parts: Vec::new(),
            });
            out.len() - 1
        });
        let column = &mut out[slot];
        let simple = match f.kind {
            FieldType::Binary if f.length == 16 => Some(Kind::Ref),
            FieldType::Binary | FieldType::Version | FieldType::Image => None,
            FieldType::Bool => Some(Kind::Bool),
            FieldType::Number => Some(Kind::Num),
            FieldType::Fixed | FieldType::Varying | FieldType::Text => Some(Kind::Str),
            FieldType::Date => Some(Kind::Date),
        };
        if f.kind == FieldType::Number {
            column.scale = f.precision;
        }
        match suffix {
            "_TYPE" => {
                column.mark = Some(i);
                column.kind = Some(Kind::Any);
            }
            "_RTREF" | "TREF" => {}
            "_L" => column.parts.push((2, i)),
            "_N" => column.parts.push((3, i)),
            "_T" => column.parts.push((4, i)),
            "_S" => column.parts.push((5, i)),
            "_RRREF" => column.parts.push((8, i)),
            _ => {
                column.parts.push((0, i));
                column.kind = simple;
            }
        }
    }
    out.retain(|c| !c.parts.is_empty());
    out
}

/// Значення колонки із запису.
pub fn cell(
    db: &mut Database,
    table: &Table,
    column: &Column,
    record: &[u8],
    blob: &Object,
) -> io::Result<Cell> {
    let Some(mark) = column.mark else {
        return match column.parts.first() {
            Some((_, i)) if column.kind.is_some() => value(db, &table.fields[*i], record, blob),
            _ => Ok(Cell::Empty),
        };
    };
    let code = raw(&table.fields[mark], record).map_or(0, |d| d[0]);
    let Some((_, i)) = column.parts.iter().find(|(c, _)| *c == code) else {
        return Ok(Cell::Empty);
    };
    let field = &table.fields[*i];
    // у складеній колонці все, крім посилань і булевих, зберігається текстом
    Ok(match value(db, field, record, blob)? {
        Cell::Num(n) => Cell::Text(plain(n, field.precision)),
        other => other,
    })
}

/// `-495210, 2` → `-4952.1`, як у вивантаженні.
fn plain(n: i64, scale: u32) -> String {
    let p = 10u64.pow(scale);
    let a = n.unsigned_abs();
    let sign = if n < 0 { "-" } else { "" };
    let mut out = format!("{sign}{}", a / p);
    if !a.is_multiple_of(p) {
        let frac = format!("{:0width$}", a % p, width = scale as usize);
        out.push('.');
        out.push_str(frac.trim_end_matches('0'));
    }
    out
}

/// `_DOCUMENT34_VT567` → `Document34.VT567`; `None` — таблиця не з даними.
pub fn logical_table(name: &str) -> Option<String> {
    const HEADS: [(&str, &str); 12] = [
        ("DOCUMENTJOURNAL", "DocumentJournal"),
        ("DOCUMENT", "Document"),
        ("REFERENCE", "Reference"),
        ("ACCRGED", "AccRgED"),
        ("ACCRG", "AccRg"),
        ("ACCUMRG", "AccumRg"),
        ("INFORG", "InfoRg"),
        ("CONST", "Const"),
        ("CHRC", "Chrc"),
        ("ACC", "Acc"),
        ("ENUM", "Enum"),
        ("CKINDS", "CKinds"),
    ];
    const MORE: [(&str, &str); 2] = [("CRG", "CRg"), ("NODE", "Node")];
    const PARTS: [(&str, &str); 2] = [("VT", "VT"), ("EXTDIM", "ExtDim")];
    let numbered = |text: &str, known: &[(&str, &str)]| -> Option<String> {
        let at = text.find(|c: char| c.is_ascii_digit())?;
        let (head, digits) = text.split_at(at);
        if !digits.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        let (_, title) = known.iter().find(|(h, _)| *h == head)?;
        Some(format!("{title}{digits}"))
    };
    let name = name.strip_prefix('_')?;
    let (head, sub) = match name.split_once('_') {
        Some((h, s)) => (h, Some(s)),
        None => (name, None),
    };
    let head = numbered(head, &HEADS).or_else(|| numbered(head, &MORE))?;
    match sub {
        None => Some(head),
        Some(s) => Some(format!("{head}.{}", numbered(s, &PARTS)?)),
    }
}

#[path = "cd_insert.rs"]
mod insert;

#[path = "cd_clone.rs"]
mod clone;
pub use clone::NewDocument;

#[path = "cd_export.rs"]
mod export;
pub use export::Moved;

#[path = "cd_apply.rs"]
mod apply;
pub use apply::{apply, apply_selected, export_choices, Applied};

#[path = "cd_post.rs"]
mod post;
pub use post::Checked;

#[cfg(test)]
#[path = "cd_tests.rs"]
mod tests;
