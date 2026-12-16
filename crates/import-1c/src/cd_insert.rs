//! Додавання запису в КОПІЮ файла `.1CD`: дані та всі індекси таблиці.
//! Усі перевірки робляться до першого запису: якщо щось не підтримується, файл не міняється.
//! Повна сторінка індексу ділиться. Не вміє: кодувати довільний текст, писати BLOB.
use super::{u32_at, Database, FieldType, Table, PAGE};
use std::io::{self, Seek, SeekFrom, Write};

/// Заголовок листка індексу разом з посиланнями на сусідів.
const LEAF_HEADER: usize = 30;
/// Скільки номерів сторінок вміщує одна таблиця розміщення.
const SLOTS: usize = PAGE / 4 - 1;

fn unsupported(text: &str) -> io::Error {
    io::Error::new(io::ErrorKind::Unsupported, text.to_string())
}

fn u16_at(data: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([data[at], data[at + 1]])
}

fn be_at(data: &[u8], at: usize) -> u32 {
    u32::from_be_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]])
}

/// Ключ порожнього тексту.
const BLANK: [u8; 2] = [0x01, 0x00];

/// Порожнє посилання на сусідню сторінку.
const NONE: u32 = u32::MAX;

/// Ключ впорядкування номера документа: «тр», далі цифри й дефіси (разом 9 знаків).
fn number_key(field: &[u8]) -> io::Result<Vec<u8>> {
    let units: Vec<u16> = field
        .chunks(2)
        .map(|p| u16::from_le_bytes([p[0], p[1]]))
        .collect();
    let text = String::from_utf16_lossy(&units);
    if text.trim().is_empty() {
        return Ok(BLANK.to_vec());
    }
    let tail = text
        .trim_end()
        .strip_prefix("тр")
        .filter(|d| d.len() == 9 && d.bytes().all(|b| b.is_ascii_digit() || b == b'-'))
        .ok_or_else(|| unsupported("такий текст в індексі кодувати ще не вміємо"))?;
    let mut key = vec![0x5c, 0xc0, 0xb4, 0x03];
    for c in tail.bytes() {
        match c {
            b'-' => key.extend([0x06, 0x10]),
            d => key.push(0x12 + 2 * (d - b'0')),
        }
    }
    key.extend([0x01, 0x0f, 0x00]);
    Ok(key)
}

/// Елементи листка: (ключ, номер запису).
pub(super) fn leaf_entries(page: &[u8], length: usize) -> io::Result<Vec<(Vec<u8>, u32)>> {
    let bad = || unsupported("незрозуміла сторінка індексу");
    let count = usize::from(u16_at(page, 2));
    let mask = u64::from(u32_at(page, 14));
    let (left_mask, right_mask) = (u64::from(u16_at(page, 18)), u64::from(u16_at(page, 20)));
    let (record_bits, left_bits) = (u16_at(page, 22), u16_at(page, 24));
    let size = usize::from(u16_at(page, 28));
    if size == 0
        || size > 8
        || LEAF_HEADER + count * size > PAGE
        || u32::from(record_bits) + u32::from(left_bits) >= 64
        || length > PAGE
    {
        return Err(bad());
    }
    let mut end = PAGE;
    let mut last = vec![0; length];
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let mut bytes = [0; 8];
        let at = LEAF_HEADER + i * size;
        bytes[..size].copy_from_slice(&page[at..at + size]);
        let entry = u64::from_le_bytes(bytes);
        let left = ((entry >> record_bits) & left_mask) as usize;
        let right = ((entry >> (record_bits + left_bits)) & right_mask) as usize;
        let taken = length.checked_sub(left + right).ok_or_else(bad)?;
        end = end.checked_sub(taken).ok_or_else(bad)?;
        if end < LEAF_HEADER + count * size {
            return Err(bad());
        }
        last[left..left + taken].copy_from_slice(&page[end..end + taken]);
        last[length - right..].fill(0);
        out.push((last.clone(), (entry & mask) as u32));
    }
    Ok(out)
}

/// Та сама сторінка з іншими елементами; помилка, якщо вони не вміщаються.
fn leaf_page(old: &[u8], entries: &[(Vec<u8>, u32)], length: usize) -> io::Result<Vec<u8>> {
    let mut mask = u32_at(old, 14);
    let (left_mask, right_mask) = (usize::from(u16_at(old, 18)), usize::from(u16_at(old, 20)));
    let (mut record_bits, left_bits) = (u16_at(old, 22), u16_at(old, 24));
    let mut size = usize::from(u16_at(old, 28));
    // номер не вміщається: елементи сторінки ширшають на байт, як це робить 1С
    let top = entries.iter().map(|(_, n)| *n).max().unwrap_or(0);
    while top > mask {
        if record_bits >= 32 || size >= 8 {
            return Err(unsupported("номер запису не вміщається в індекс"));
        }
        record_bits = (record_bits + 8).min(32);
        size += 1;
        mask = u32::MAX >> (32 - record_bits);
    }
    let mut table = Vec::new();
    let mut tail: Vec<&[u8]> = Vec::new();
    // попередній ключ і скільки його байтів записано: кінцеві нулі не записуються
    let mut previous: Option<(&[u8], usize)> = None;
    for (key, record) in entries {
        let zeros = key.iter().rev().take_while(|b| **b == 0).count();
        let right = zeros.min(right_mask);
        // Спільний початок не заходить у незаписані нулі попереднього ключа: 1С так не робить,
        // а chdbfl вважає інше кодування неузгодженістю даних та індексів.
        let left = previous.map_or(0, |(p, stored)| {
            let same = key.iter().zip(p).take_while(|(a, b)| a == b).count();
            same.min(length - right).min(stored).min(left_mask)
        });
        let entry = u64::from(*record)
            | (left as u64) << record_bits
            | (right as u64) << (record_bits + left_bits);
        table.extend_from_slice(&entry.to_le_bytes()[..size]);
        tail.push(&key[left..length - right]);
        previous = Some((key, length - right));
    }
    let keys: usize = tail.iter().map(|k| k.len()).sum();
    let spare = PAGE
        .checked_sub(LEAF_HEADER + table.len() + keys)
        .ok_or_else(|| unsupported("сторінка індексу повна: поділ ще не підтримується"))?;
    let mut page = old[..LEAF_HEADER].to_vec();
    page[2..4].copy_from_slice(&(entries.len() as u16).to_le_bytes());
    page[12..14].copy_from_slice(&(spare as u16).to_le_bytes());
    page[14..18].copy_from_slice(&mask.to_le_bytes());
    page[22..24].copy_from_slice(&record_bits.to_le_bytes());
    page[28..30].copy_from_slice(&(size as u16).to_le_bytes());
    page.extend(table);
    page.resize(page.len() + spare, 0);
    for key in tail.iter().rev() {
        page.extend_from_slice(key);
    }
    Ok(page)
}

/// Заміна байтів в об'єкті індексів: (зсув, нові байти).
type Change = (u64, Vec<u8>);
/// Ключ і номер запису.
type Key = (Vec<u8>, u32);

/// Що передати рівнем вище.
enum Up {
    /// Найбільший ключ піддерева змінився.
    Max(Key),
    /// Сторінку поділено: найбільші ключі та місця обох половин.
    Split(Key, u64, Key, u64),
}

fn offset(at: u64) -> io::Result<u32> {
    u32::try_from(at).map_err(|_| unsupported("індекс завеликий"))
}

/// Вузол з елементами (ключ, номер запису, місце дочірньої сторінки).
fn node_page(head: &[u8], entries: &[(Key, u32)], length: usize) -> Vec<u8> {
    let mut page = head[..12].to_vec();
    page[2..4].copy_from_slice(&(entries.len() as u16).to_le_bytes());
    for ((key, number), child) in entries {
        page.extend_from_slice(&key[..length]);
        page.extend(number.to_be_bytes());
        page.extend(child.to_be_bytes());
    }
    page.resize(PAGE, 0);
    page
}

/// Прибирає порожню сторінку з ланцюжка сусідів.
fn unlink(page: &[u8], changes: &mut Vec<Change>) {
    let (previous, next) = (u32_at(page, 4), u32_at(page, 8));
    if previous != NONE && previous != 0 {
        changes.push((u64::from(previous) + 8, next.to_le_bytes().to_vec()));
    }
    if next != NONE && next != 0 {
        changes.push((u64::from(next) + 4, previous.to_le_bytes().to_vec()));
    }
}

/// Елементи вузла: (ключ, номер запису), місце дочірньої сторінки.
fn node_entries(page: &[u8], length: usize) -> Vec<(Key, u32)> {
    (0..usize::from(u16_at(page, 2)))
        .map(|i| {
            let e = 12 + i * (length + 8);
            let key = page[e..e + length].to_vec();
            let number = be_at(page, e + length);
            ((key, number), be_at(page, e + length + 4))
        })
        .collect()
}

/// Ключ запису для одного індексу.
fn index_key(
    table: &Table,
    fields: &[String],
    record: &[u8],
    length: usize,
) -> io::Result<Vec<u8>> {
    let mut key = Vec::with_capacity(length);
    for name in fields {
        let field = table
            .fields
            .iter()
            .find(|f| f.name == *name)
            .ok_or_else(|| unsupported("індекс за невідомим полем"))?;
        let bytes = &record[field.offset..field.offset + field.size()];
        match field.kind {
            FieldType::Fixed if !field.nullable => key.extend(number_key(bytes)?),
            // порожній текст змінної довжини
            FieldType::Varying if !field.nullable && bytes.starts_with(&[0, 0]) => {
                key.extend(BLANK)
            }
            FieldType::Fixed | FieldType::Varying | FieldType::Text => {
                return Err(unsupported("такий текст в індексі кодувати ще не вміємо"))
            }
            _ => key.extend_from_slice(bytes),
        }
    }
    if key.len() > length {
        return Err(unsupported("ключ довший за індекс"));
    }
    key.resize(length, 0);
    Ok(key)
}

/// Зв'язує половини поділеної сторінки між собою та з сусідом праворуч.
fn link(
    left: &mut [u8],
    right: &mut [u8],
    at: u64,
    new: u64,
    changes: &mut Vec<Change>,
) -> io::Result<()> {
    let next = u32_at(left, 8);
    let flags = u16_at(left, 0) & !1;
    left[0..2].copy_from_slice(&flags.to_le_bytes());
    right[0..2].copy_from_slice(&flags.to_le_bytes());
    left[8..12].copy_from_slice(&offset(new)?.to_le_bytes());
    right[4..8].copy_from_slice(&offset(at)?.to_le_bytes());
    right[8..12].copy_from_slice(&next.to_le_bytes());
    if next != NONE && next != 0 {
        changes.push((u64::from(next) + 4, offset(new)?.to_le_bytes().to_vec()));
    }
    Ok(())
}

impl Database {
    fn put_at(&mut self, page: u32, at: usize, data: &[u8]) -> io::Result<()> {
        self.file
            .seek(SeekFrom::Start(u64::from(page) * PAGE as u64 + at as u64))?;
        self.file.write_all(data)
    }

    /// Дописує об'єкту сторінки в кінці файла; довжину об'єкта не змінює.
    fn extend_object(
        &mut self,
        number: u32,
        object: &mut super::Object,
        add: usize,
    ) -> io::Result<()> {
        for _ in 0..add {
            let head = self.page(number)?;
            let tables: Vec<u32> = (0..(PAGE - 24) / 4)
                .map(|i| u32_at(&head, 24 + 4 * i))
                .take_while(|p| *p != 0)
                .collect();
            let mut used = match tables.last() {
                Some(last) => u32_at(&self.page(*last)?, 0) as usize,
                None => SLOTS,
            };
            let slots = if used < SLOTS {
                tables[tables.len() - 1]
            } else {
                if tables.len() >= (PAGE - 24) / 4 {
                    return Err(unsupported("таблиці розміщення вичерпані"));
                }
                used = 0;
                let page = self.append_page()?;
                self.put_at(number, 24 + 4 * tables.len(), &page.to_le_bytes())?;
                page
            };
            let new = self.append_page()?;
            self.put_at(slots, 4 + 4 * used, &new.to_le_bytes())?;
            self.put_at(slots, 0, &(used as u32 + 1).to_le_bytes())?;
            object.pages.push(new);
        }
        Ok(())
    }

    /// Дописує значення в кінець сховища BLOB таблиці; повертає те, що лягає в поле:
    /// номер першого блока й довжину в байтах. Вільні блоки повторно не використовуються.
    pub(super) fn append_blob(&mut self, table: &Table, data: &[u8]) -> io::Result<[u8; 8]> {
        const BLOCK: usize = 256;
        const BODY: usize = BLOCK - 6;
        let mut value = [0; 8];
        if data.is_empty() {
            return Ok(value);
        }
        if table.blob == 0 {
            return Err(unsupported("у таблиці немає сховища текстів"));
        }
        let mut object = self.object(table.blob)?;
        // нульовий блок зарезервований
        let first = object.length.div_ceil(BLOCK as u64).max(1);
        let count = data.len().div_ceil(BODY);
        let start = u32::try_from(first).map_err(|_| unsupported("сховище текстів завелике"))?;
        let mut out = Vec::with_capacity(count * BLOCK);
        for (i, part) in data.chunks(BODY).enumerate() {
            let next = if i + 1 < count {
                start + i as u32 + 1
            } else {
                0
            };
            out.extend(next.to_le_bytes());
            out.extend((part.len() as u16).to_le_bytes());
            out.extend_from_slice(part);
            out.resize((i + 1) * BLOCK, 0);
        }
        let at = first * BLOCK as u64;
        let length = at + out.len() as u64;
        let need = (length.div_ceil(PAGE as u64) as usize).saturating_sub(object.pages.len());
        self.extend_object(table.blob, &mut object, need)?;
        self.put_at(table.blob, 8, &offset(length)?.to_le_bytes())?;
        object.length = length;
        self.write(&object, at, &out)?;
        value[..4].copy_from_slice(&start.to_le_bytes());
        value[4..].copy_from_slice(&(data.len() as u32).to_le_bytes());
        Ok(value)
    }

    /// Нова порожня сторінка в кінці файла.
    fn append_page(&mut self) -> io::Result<u32> {
        let new = u32::try_from(self.pages).map_err(|_| unsupported("файл завеликий"))?;
        self.put_at(new, 0, &[0; PAGE])?;
        self.pages += 1;
        self.put_at(0, 12, &(new + 1).to_le_bytes())?;
        Ok(new)
    }

    /// Вилучає запис, як це робить 1С: ключі зникають з індексів, а сам запис стає
    /// в ланцюжок вільних (голова ланцюжка — у нульовому записі).
    pub fn delete_record(&mut self, table: &Table, number: u32) -> io::Result<()> {
        if !self.writable {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "файл відкрито лише для читання",
            ));
        }
        let data = self.object(table.data)?;
        let at = u64::from(number) * table.record as u64;
        let mut record = vec![0; table.record];
        self.read(&data, at, &mut record)?;
        if number == 0 || record[0] != 0 {
            return Err(unsupported("такого запису немає"));
        }
        let mut changes = Vec::new();
        let mut index = None;
        if !table.indexes.is_empty() {
            let object = self.object(table.index)?;
            let mut heads = vec![0; 4 + 4 * table.indexes.len()];
            self.read(&object, 0, &mut heads)?;
            for (i, fields) in table.indexes.iter().enumerate() {
                let head = u64::from(u32_at(&heads, 4 + 4 * i));
                changes.extend(self.index_removal(table, &object, head, fields, &record, number)?);
            }
            index = Some(object);
        }
        if let Some(object) = index {
            for (at, bytes) in changes {
                self.write(&object, at, &bytes)?;
            }
        }
        let mut head = [0; 5];
        self.read(&data, 0, &mut head)?;
        let mut free = vec![0; table.record];
        free[0] = 1;
        free[1..5].copy_from_slice(&head[1..5]);
        self.write(&data, at, &free)?;
        self.write(&data, 1, &number.to_le_bytes())
    }

    /// Що змінити в одному індексі, щоб з нього зник запис.
    fn index_removal(
        &mut self,
        table: &Table,
        object: &super::Object,
        header_at: u64,
        fields: &[String],
        record: &[u8],
        number: u32,
    ) -> io::Result<Vec<Change>> {
        let mut header = [0; 6];
        self.read(object, header_at, &mut header)?;
        let length = usize::from(u16_at(&header, 4));
        let key = index_key(table, fields, record, length)?;
        let step = length + 8;
        let mut at = u64::from(u32_at(&header, 0));
        let mut path = Vec::new();
        let mut page = vec![0; PAGE];
        loop {
            self.read(object, at, &mut page)?;
            if u16_at(&page, 0) & 2 != 0 {
                break;
            }
            let count = usize::from(u16_at(&page, 2));
            if count == 0 || 12 + count * step > PAGE || path.len() > 16 {
                return Err(unsupported("незрозуміла сторінка індексу"));
            }
            let found = (0..count)
                .find(|i| {
                    let e = 12 + i * step;
                    (&page[e..e + length], be_at(&page, e + length)) >= (&key[..], number)
                })
                .unwrap_or(count - 1);
            let child = u64::from(be_at(&page, 12 + found * step + length + 4));
            path.push((at, page.clone(), found));
            at = child;
        }
        let mut entries = leaf_entries(&page, length)?;
        let place = entries
            .iter()
            .position(|(k, n)| *n == number && *k == key)
            .ok_or_else(|| unsupported("ключа запису немає в індексі"))?;
        entries.remove(place);
        let mut changes = Vec::new();
        // що зробити рівнем вище: новий найбільший ключ або прибрати порожню сторінку
        let mut up = if !entries.is_empty() || path.is_empty() {
            changes.push((at, leaf_page(&page, &entries, length)?));
            (place == entries.len() && !entries.is_empty())
                .then(|| Some(entries[entries.len() - 1].clone()))
        } else {
            unlink(&page, &mut changes);
            Some(None)
        };
        while let Some(news) = up.take() {
            let Some((at, page, found)) = path.pop() else {
                break;
            };
            let mut nodes = node_entries(&page, length);
            let was_last = found + 1 == nodes.len();
            match news {
                Some(top) => {
                    nodes[found].0 = top;
                    changes.push((at, node_page(&page, &nodes, length)));
                    if was_last {
                        up = Some(Some(nodes[found].0.clone()));
                    }
                }
                None => {
                    nodes.remove(found);
                    if !nodes.is_empty() {
                        changes.push((at, node_page(&page, &nodes, length)));
                        if was_last {
                            up = Some(Some(nodes[nodes.len() - 1].0.clone()));
                        }
                    } else if path.is_empty() {
                        // спорожнів корінь: стає порожнім листком
                        return Err(unsupported("вилучення останнього ключа індексу"));
                    } else {
                        unlink(&page, &mut changes);
                        up = Some(None);
                    }
                }
            }
        }
        Ok(changes)
    }

    /// Чи вдасться додати запис: ключі всіх індексів складаються. Нічого не пише.
    pub(super) fn can_insert(&mut self, table: &Table, record: &[u8]) -> io::Result<()> {
        if record.len() != table.record || record[0] != 0 || table.data == 0 {
            return Err(unsupported("запис не підходить до таблиці"));
        }
        if table.indexes.is_empty() {
            return Ok(());
        }
        let number = u32::try_from(self.object(table.data)?.length / table.record as u64)
            .map_err(|_| unsupported("забагато записів"))?;
        let object = self.object(table.index)?;
        let mut heads = vec![0; 4 + 4 * table.indexes.len()];
        self.read(&object, 0, &mut heads)?;
        let mut end = object.length;
        for (i, fields) in table.indexes.iter().enumerate() {
            let head = u64::from(u32_at(&heads, 4 + 4 * i));
            self.index_changes(table, &object, head, fields, record, number, &mut end)?;
        }
        Ok(())
    }

    /// Додає запис (разом із байтом «живий») і всі його ключі. Повертає номер запису.
    pub fn insert_record(&mut self, table: &Table, record: &[u8]) -> io::Result<u32> {
        if !self.writable {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "файл відкрито лише для читання",
            ));
        }
        if record.len() != table.record || record[0] != 0 || table.data == 0 {
            return Err(unsupported("запис не підходить до таблиці"));
        }
        let mut data = self.object(table.data)?;
        let number = u32::try_from(data.length / table.record as u64)
            .map_err(|_| unsupported("забагато записів"))?;
        let mut changes = Vec::new();
        let mut index = None;
        if !table.indexes.is_empty() {
            let object = self.object(table.index)?;
            let mut heads = vec![0; 4 + 4 * table.indexes.len()];
            self.read(&object, 0, &mut heads)?;
            let mut end = object.length.div_ceil(PAGE as u64) * PAGE as u64;
            for (i, fields) in table.indexes.iter().enumerate() {
                let head = u64::from(u32_at(&heads, 4 + 4 * i));
                changes.extend(
                    self.index_changes(table, &object, head, fields, record, number, &mut end)?,
                );
            }
            index = Some((object, end));
        }
        // місце для даних: за потреби нові сторінки в кінці файла
        let length = data.length + table.record as u64;
        let need = (length.div_ceil(PAGE as u64) as usize).saturating_sub(data.pages.len());
        self.extend_object(table.data, &mut data, need)?;
        self.put_at(table.data, 8, &offset(length)?.to_le_bytes())?;
        let at = data.length;
        data.length = length;
        self.write(&data, at, record)?;
        if let Some((mut object, end)) = index {
            if end > object.length {
                let need = ((end / PAGE as u64) as usize).saturating_sub(object.pages.len());
                self.extend_object(table.index, &mut object, need)?;
                self.put_at(table.index, 8, &offset(end)?.to_le_bytes())?;
                object.length = end;
            }
            for (at, bytes) in changes {
                self.write(&object, at, &bytes)?;
            }
        }
        Ok(number)
    }

    /// Що треба змінити в одному індексі, щоб у ньому з'явився запис.
    #[allow(clippy::too_many_arguments)]
    fn index_changes(
        &mut self,
        table: &Table,
        object: &super::Object,
        header_at: u64,
        fields: &[String],
        record: &[u8],
        number: u32,
        end: &mut u64,
    ) -> io::Result<Vec<Change>> {
        let mut header = [0; 6];
        self.read(object, header_at, &mut header)?;
        let length = usize::from(u16_at(&header, 4));
        let key = index_key(table, fields, record, length)?;

        let mut at = u64::from(u32_at(&header, 0));
        // шлях донизу: (місце вузла, його вміст, вибраний елемент)
        let mut path = Vec::new();
        let mut page = vec![0; PAGE];
        loop {
            self.read(object, at, &mut page)?;
            if u16_at(&page, 0) & 2 != 0 {
                break;
            }
            let count = usize::from(u16_at(&page, 2));
            let step = length + 8;
            if count == 0 || 12 + count * step > PAGE || path.len() > 16 {
                return Err(unsupported("незрозуміла сторінка індексу"));
            }
            let found = (0..count)
                .find(|i| {
                    let e = 12 + i * step;
                    (&page[e..e + length], be_at(&page, e + length)) >= (&key[..], number)
                })
                .unwrap_or(count - 1);
            let e = 12 + found * step;
            let child = u64::from(be_at(&page, e + length + 4));
            path.push((at, page.clone(), found));
            at = child;
        }
        let mut entries = leaf_entries(&page, length)?;
        let place = entries.partition_point(|(k, n)| (k, *n) < (&key, number));
        entries.insert(place, (key, number));
        let mut changes = Vec::new();
        let mut up = match leaf_page(&page, &entries, length) {
            Ok(new) => {
                changes.push((at, new));
                (place + 1 == entries.len()).then(|| Up::Max(entries[place].clone()))
            }
            Err(_) => {
                let middle = entries.len() / 2;
                let mut left = leaf_page(&page, &entries[..middle], length)?;
                let mut right = leaf_page(&page, &entries[middle..], length)?;
                let new = *end;
                *end += PAGE as u64;
                link(&mut left, &mut right, at, new, &mut changes)?;
                changes.push((at, left));
                changes.push((new, right));
                let low = entries[middle - 1].clone();
                let high = entries[entries.len() - 1].clone();
                Some(Up::Split(low, at, high, new))
            }
        };
        let step = length + 8;
        while let Some(news) = up.take() {
            let Some((at, page, found)) = path.pop() else {
                // поділено корінь: новий вузол над половинами
                if let Up::Split(low, left, high, right) = news {
                    let new = *end;
                    *end += PAGE as u64;
                    let mut head = [0u8; 12];
                    head[0] = 1;
                    head[4..12].fill(0xff);
                    let both = [(low, offset(left)?), (high, offset(right)?)];
                    changes.push((new, node_page(&head, &both, length)));
                    changes.push((header_at, offset(new)?.to_le_bytes().to_vec()));
                }
                break;
            };
            let mut nodes = node_entries(&page, length);
            let was_last = found + 1 == nodes.len();
            match news {
                Up::Max(top) => {
                    if top <= nodes[found].0 {
                        break;
                    }
                    nodes[found].0 = top;
                }
                Up::Split(low, left, high, right) => {
                    nodes[found] = (low, offset(left)?);
                    nodes.insert(found + 1, (high, offset(right)?));
                }
            }
            if 12 + nodes.len() * step <= PAGE {
                changes.push((at, node_page(&page, &nodes, length)));
                if was_last {
                    up = Some(Up::Max(nodes[nodes.len() - 1].0.clone()));
                }
            } else {
                let middle = nodes.len() / 2;
                let mut left = node_page(&page, &nodes[..middle], length);
                let mut right = node_page(&page, &nodes[middle..], length);
                let new = *end;
                *end += PAGE as u64;
                link(&mut left, &mut right, at, new, &mut changes)?;
                changes.push((at, left));
                changes.push((new, right));
                let low = nodes[middle - 1].0.clone();
                let high = nodes[nodes.len() - 1].0.clone();
                up = Some(Up::Split(low, at, high, new));
            }
        }
        Ok(changes)
    }
}

#[path = "cd_verify.rs"]
mod verify;

#[cfg(test)]
#[path = "cd_insert_tests.rs"]
mod tests;
