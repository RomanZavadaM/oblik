//! Копія документа в КОПІЇ файла `.1CD`: сам документ, його табличні частини та рядки
//! журналів. Нова копія непроведена. Проводки й регістри не створюються, тексти BLOB
//! (коментарі) не переносяться.
use super::{encode_text, Database, FieldType, Table};
use std::io;

/// Що саме записати замість значень зразка.
pub struct NewDocument {
    pub id: [u8; 16],
    pub number: String,
    /// Дата в тому вигляді, що в записі: РРРР ММ ДД гг хх сс двійково-десятково.
    pub date: [u8; 7],
}

pub(super) fn refuse(text: &str) -> io::Error {
    io::Error::new(io::ErrorKind::Unsupported, text.to_string())
}

pub(super) fn value<'a>(table: &Table, record: &'a [u8], name: &str) -> Option<&'a [u8]> {
    let field = &table.fields[table.field(name)?];
    Some(&record[field.offset..field.offset + field.size()])
}

/// Записує значення поля, якщо воно в таблиці є.
pub(super) fn set(table: &Table, record: &mut [u8], name: &str, bytes: &[u8]) -> io::Result<()> {
    if let Some(i) = table.field(name) {
        let field = &table.fields[i];
        if bytes.len() != field.size() {
            return Err(refuse("значення не підходить до поля"));
        }
        record[field.offset..field.offset + bytes.len()].copy_from_slice(bytes);
    }
    Ok(())
}

pub(super) fn number_text(table: &Table, record: &[u8]) -> String {
    let units: Vec<u16> = value(table, record, "_NUMBER")
        .unwrap_or(&[])
        .as_chunks::<2>()
        .0
        .iter()
        .map(|p| u16::from_le_bytes(*p))
        .collect();
    String::from_utf16_lossy(&units).trim_end().to_string()
}

/// Тексти BLOB стають порожніми: два записи не ділять один блоб.
pub(super) fn drop_blobs(table: &Table, record: &mut [u8]) {
    for field in &table.fields {
        if matches!(field.kind, FieldType::Text | FieldType::Image) {
            let end = field.offset + field.size();
            record[end - 8..end].fill(0);
        }
    }
}

impl Database {
    /// Наступна версія запису: у таблиці вони не повторюються.
    pub(super) fn next_version(&mut self, table: &Table, record: &mut [u8]) -> io::Result<()> {
        let Some(field) = table.fields.iter().find(|f| f.kind == FieldType::Version) else {
            return Ok(());
        };
        let at = field.offset;
        let mut top = 0;
        self.records(table, &mut |_, r, _| {
            top = top.max(u32::from_le_bytes([r[at], r[at + 1], r[at + 2], r[at + 3]]));
            Ok(())
        })?;
        let mut version = [0; 8];
        version[..4].copy_from_slice(&(top + 1).to_le_bytes());
        record[at..at + 8].copy_from_slice(&version);
        record[at + 8..at + 16].copy_from_slice(&version);
        Ok(())
    }

    /// Рядки таблиці, у яких поле `name` дорівнює `wanted`.
    pub(super) fn matching(
        &mut self,
        table: &Table,
        name: &str,
        wanted: &[u8],
    ) -> io::Result<Vec<Vec<u8>>> {
        let mut found = Vec::new();
        self.records(table, &mut |_, r, _| {
            if value(table, r, name) == Some(wanted) {
                found.push(r.to_vec());
            }
            Ok(())
        })?;
        Ok(found)
    }

    /// Копіює документ `source` таблиці `name`. Повертає (таблиця, номер запису).
    pub fn clone_document(
        &mut self,
        name: &str,
        source: &[u8; 16],
        new: &NewDocument,
    ) -> io::Result<Vec<(String, u32)>> {
        let tables = self.tables()?;
        let document = tables
            .iter()
            .find(|t| t.name == name)
            .ok_or_else(|| refuse("такої таблиці немає"))?;
        let template = self
            .matching(document, "_IDRREF", source)?
            .pop()
            .ok_or_else(|| refuse("зразок не знайдено"))?;
        if !self.matching(document, "_IDRREF", &new.id)?.is_empty() {
            return Err(refuse("таке посилання вже є"));
        }
        // префікс номера — початок року дати
        let mut year = [0; 7];
        year[..2].copy_from_slice(&new.date[..2]);
        year[2] = 1;
        year[3] = 1;
        let mut record = template.clone();
        set(document, &mut record, "_IDRREF", &new.id)?;
        if let Some(i) = document.field("_NUMBER") {
            let text = encode_text(&document.fields[i], &new.number)?;
            set(document, &mut record, "_NUMBER", &text)?;
        }
        set(document, &mut record, "_DATE_TIME", &new.date)?;
        set(document, &mut record, "_NUMBERPREFIX", &year)?;
        set(document, &mut record, "_POSTED", &[0])?;
        set(document, &mut record, "_MARKED", &[0])?;
        drop_blobs(document, &mut record);
        self.next_version(document, &mut record)?;
        let mut taken = false;
        let wanted = number_text(document, &record);
        self.records(document, &mut |_, r, _| {
            taken |= number_text(document, r) == wanted
                && value(document, r, "_NUMBERPREFIX") == value(document, &record, "_NUMBERPREFIX");
            Ok(())
        })?;
        if taken {
            return Err(refuse("такий номер уже є"));
        }

        // усі рядки готуються до першого запису
        let mut rows: Vec<(&Table, Vec<u8>)> = vec![(document, record)];
        let part = format!("{name}_VT");
        let owner = format!("{name}_IDRREF");
        for table in tables.iter().filter(|t| t.name.starts_with(&part)) {
            for mut row in self.matching(table, &owner, source)? {
                set(table, &mut row, &owner, &new.id)?;
                drop_blobs(table, &mut row);
                self.next_version(table, &mut row)?;
                rows.push((table, row));
            }
        }
        for table in tables
            .iter()
            .filter(|t| t.name.starts_with("_DOCUMENTJOURNAL"))
        {
            for mut row in self.matching(table, "_DOCUMENTRREF", source)? {
                set(table, &mut row, "_DOCUMENTRREF", &new.id)?;
                set(table, &mut row, "_DATE_TIME", &new.date)?;
                set(table, &mut row, "_POSTED", &[0])?;
                set(table, &mut row, "_MARKED", &[0])?;
                if let Some(i) = table.field("_NUMBER") {
                    let text = encode_text(&table.fields[i], &new.number)?;
                    set(table, &mut row, "_NUMBER", &text)?;
                }
                drop_blobs(table, &mut row);
                self.next_version(table, &mut row)?;
                rows.push((table, row));
            }
        }
        for (table, row) in &rows {
            self.can_insert(table, row)?;
        }
        rows.into_iter()
            .map(|(table, row)| Ok((table.name.clone(), self.insert_record(table, &row)?)))
            .collect()
    }
}

#[cfg(test)]
#[path = "cd_clone_tests.rs"]
pub(super) mod tests;
