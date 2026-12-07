//! Додавання запису в КОПІЮ файла `.1CD`: дані та всі індекси таблиці.
//! Усі перевірки робляться до першого запису: якщо щось не підтримується, файл не міняється.
//! Не вміє: ділити повну сторінку індексу, кодувати довільний текст, писати BLOB.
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

/// Ключ впорядкування номера документа. Перевірено лише для «тр» і дев'яти цифр.
fn number_key(field: &[u8]) -> io::Result<Vec<u8>> {
    let units: Vec<u16> = field
        .chunks(2)
        .map(|p| u16::from_le_bytes([p[0], p[1]]))
        .collect();
    let text = String::from_utf16_lossy(&units);
    let digits = text
        .trim_end()
        .strip_prefix("тр")
        .filter(|d| d.len() == 9 && d.bytes().all(|b| b.is_ascii_digit()))
        .ok_or_else(|| unsupported("такий текст в індексі кодувати ще не вміємо"))?;
    let mut key = vec![0x5c, 0xc0, 0xb4, 0x03];
    key.extend(digits.bytes().map(|d| 0x12 + 2 * (d - b'0')));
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
    if size == 0 || size > 8 || LEAF_HEADER + count * size > PAGE {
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
        last[left..left + taken].copy_from_slice(&page[end..end + taken]);
        last[length - right..].fill(0);
        out.push((last.clone(), (entry & mask) as u32));
    }
    Ok(out)
}

/// Та сама сторінка з іншими елементами; помилка, якщо вони не вміщаються.
fn leaf_page(old: &[u8], entries: &[(Vec<u8>, u32)], length: usize) -> io::Result<Vec<u8>> {
    let mask = u32_at(old, 14);
    let (left_mask, right_mask) = (usize::from(u16_at(old, 18)), usize::from(u16_at(old, 20)));
    let (record_bits, left_bits) = (u16_at(old, 22), u16_at(old, 24));
    let size = usize::from(u16_at(old, 28));
    let mut table = Vec::new();
    let mut tail: Vec<&[u8]> = Vec::new();
    let mut previous: Option<&[u8]> = None;
    for (key, record) in entries {
        if *record > mask {
            return Err(unsupported("номер запису не вміщається в індекс"));
        }
        let zeros = key.iter().rev().take_while(|b| **b == 0).count();
        let right = zeros.min(right_mask);
        let left = previous.map_or(0, |p| {
            let same = key.iter().zip(p).take_while(|(a, b)| a == b).count();
            same.min(length - right).min(left_mask)
        });
        let entry = u64::from(*record)
            | (left as u64) << record_bits
            | (right as u64) << (record_bits + left_bits);
        table.extend_from_slice(&entry.to_le_bytes()[..size]);
        tail.push(&key[left..length - right]);
        previous = Some(key);
    }
    let keys: usize = tail.iter().map(|k| k.len()).sum();
    let spare = PAGE
        .checked_sub(LEAF_HEADER + table.len() + keys)
        .ok_or_else(|| unsupported("сторінка індексу повна: поділ ще не підтримується"))?;
    let mut page = old[..LEAF_HEADER].to_vec();
    page[2..4].copy_from_slice(&(entries.len() as u16).to_le_bytes());
    page[12..14].copy_from_slice(&(spare as u16).to_le_bytes());
    page.extend(table);
    page.resize(page.len() + spare, 0);
    for key in tail.iter().rev() {
        page.extend_from_slice(key);
    }
    Ok(page)
}

/// Заміна байтів в об'єкті індексів: (зсув, нові байти).
type Change = (u64, Vec<u8>);

impl Database {
    fn put_at(&mut self, page: u32, at: usize, data: &[u8]) -> io::Result<()> {
        self.file
            .seek(SeekFrom::Start(u64::from(page) * PAGE as u64 + at as u64))?;
        self.file.write_all(data)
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
            for (i, fields) in table.indexes.iter().enumerate() {
                let head = u64::from(u32_at(&heads, 4 + 4 * i));
                changes.extend(self.index_changes(table, &object, head, fields, record, number)?);
            }
            index = Some(object);
        }
        // місце для даних: за потреби нова сторінка в кінці файла
        let length = data.length + table.record as u64;
        let mut grow = None;
        if length > (data.pages.len() * PAGE) as u64 {
            if length > ((data.pages.len() + 1) * PAGE) as u64 {
                return Err(unsupported("запис довший за сторінку"));
            }
            let head = self.page(table.data)?;
            let last = (0..(PAGE - 24) / 4)
                .map(|i| u32_at(&head, 24 + 4 * i))
                .take_while(|p| *p != 0)
                .last()
                .ok_or_else(|| unsupported("немає таблиці розміщення"))?;
            let used = u32_at(&self.page(last)?, 0) as usize;
            if used >= SLOTS {
                return Err(unsupported("таблиця розміщення повна"));
            }
            grow = Some((last, used));
        }

        if let Some((slots, used)) = grow {
            let new = u32::try_from(self.pages).map_err(|_| unsupported("файл завеликий"))?;
            self.put_at(new, 0, &[0; PAGE])?;
            self.pages += 1;
            self.put_at(0, 12, &(new + 1).to_le_bytes())?;
            self.put_at(slots, 4 + 4 * used, &new.to_le_bytes())?;
            self.put_at(slots, 0, &(used as u32 + 1).to_le_bytes())?;
            data.pages.push(new);
        }
        self.put_at(table.data, 8, &(length as u32).to_le_bytes())?;
        let at = data.length;
        data.length = length;
        self.write(&data, at, record)?;
        if let Some(object) = index {
            for (at, bytes) in changes {
                self.write(&object, at, &bytes)?;
            }
        }
        Ok(number)
    }

    /// Що треба змінити в одному індексі, щоб у ньому з'явився запис.
    fn index_changes(
        &mut self,
        table: &Table,
        object: &super::Object,
        head: u64,
        fields: &[String],
        record: &[u8],
        number: u32,
    ) -> io::Result<Vec<Change>> {
        let mut header = [0; 6];
        self.read(object, head, &mut header)?;
        let length = usize::from(u16_at(&header, 4));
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

        let mut at = u64::from(u32_at(&header, 0));
        // шлях донизу: (місце елемента, його ключ і номер, чи він останній у вузлі)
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
            let top = (page[e..e + length].to_vec(), be_at(&page, e + length));
            path.push((at + e as u64, top, found + 1 == count));
            at = u64::from(be_at(&page, e + length + 4));
        }
        let mut entries = leaf_entries(&page, length)?;
        let place = entries.partition_point(|(k, n)| (k, *n) < (&key, number));
        entries.insert(place, (key.clone(), number));
        let mut changes = vec![(at, leaf_page(&page, &entries, length)?)];
        // новий найбільший ключ листка записується у вузли над ним
        if place + 1 == entries.len() {
            for (at, top, last) in path.into_iter().rev() {
                if (&key, number) > (&top.0, top.1) {
                    let mut bytes = key.clone();
                    bytes.extend(number.to_be_bytes());
                    changes.push((at, bytes));
                }
                if !last {
                    break;
                }
            }
        }
        Ok(changes)
    }
}

#[cfg(test)]
#[path = "cd_insert_tests.rs"]
mod tests;
