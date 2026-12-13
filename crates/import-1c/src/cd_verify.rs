//! Діагностика копії без зміни даних. Один байт стану на запис поточної таблиці.
use super::{leaf_entries, node_entries, u16_at, u32_at, Database, Table, PAGE};
use crate::cd::Object;
use std::collections::HashSet;
use std::io;

fn invalid(msg: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg)
}

impl Database {
    /// Перевірка розміру, ланцюжка вилучених записів та покриття кожного індексу.
    /// Не порівнює бухгалтерські суми і не замінює перевірку прикладною програмою.
    pub fn verify_table(&mut self, table: &Table) -> io::Result<usize> {
        let header = self.page(0)?;
        if self.file.metadata()?.len() != self.pages * PAGE as u64
            || self.pages != u64::from(u32_at(&header, 12))
        {
            return Err(invalid("довжина файла не відповідає заголовку"));
        }
        if table.data == 0 {
            return Ok(0);
        }
        let data = self.object(table.data)?;
        let width = table.record as u64;
        if !data.length.is_multiple_of(width) {
            return Err(invalid("неповний запис таблиці"));
        }
        if data.length == 0 {
            return Ok(0);
        }
        let count = (data.length / width) as usize;
        let mut states = vec![0u8; count];
        // 0 — вільний, 1 — живий, 2 — перевірений в індексі, 3 — службовий.
        states[0] = 3;
        let mut head = [0; 5];
        self.read(&data, 0, &mut head)?;
        let mut next = u32_at(&head, 1) as usize;
        while next != 0 {
            if next >= count || states[next] != 0 {
                return Err(invalid("обрив або цикл вільних записів"));
            }
            self.read(&data, next as u64 * width, &mut head)?;
            if head[0] == 0 {
                return Err(invalid("живий запис у списку вільних"));
            }
            states[next] = 3;
            next = u32_at(&head, 1) as usize;
        }
        let mut live = 0;
        let batch = (1_048_576 / table.record).max(1);
        let mut buffer = Vec::new();
        for (n, part) in states.chunks_mut(batch).enumerate() {
            buffer.resize(part.len() * table.record, 0);
            self.read(&data, (n * batch) as u64 * width, &mut buffer)?;
            for (state, row) in part.iter_mut().zip(buffer.chunks_exact(table.record)) {
                if *state == 3 {
                    continue;
                }
                if row[0] != 0 {
                    return Err(invalid("вилучений запис поза списком вільних"));
                }
                *state = 1;
                live += 1;
            }
        }
        if !table.indexes.is_empty() {
            let object = self.object(table.index)?;
            for i in 0..table.indexes.len() {
                self.verify_index(&object, i, &mut states)?;
            }
        }
        Ok(live)
    }

    fn verify_index(&mut self, object: &Object, i: usize, states: &mut [u8]) -> io::Result<()> {
        let mut offset = [0; 4];
        self.read(object, 4 + i as u64 * 4, &mut offset)?;
        let mut header = [0; 6];
        let at = u64::from(u32_at(&offset, 0));
        if at == 0 || !at.is_multiple_of(PAGE as u64) {
            return Err(invalid("некоректний заголовок індексу"));
        }
        self.read(object, at, &mut header)?;
        let length = usize::from(u16_at(&header, 4));
        if length == 0 || length > PAGE - 20 {
            return Err(invalid("некоректна довжина ключа"));
        }
        let mut pending = vec![u32_at(&header, 0)];
        let mut visited = HashSet::new();
        let mut page = vec![0; PAGE];
        let mut last = None;
        while let Some(pos) = pending.pop() {
            if pos == 0 || !(pos as usize).is_multiple_of(PAGE) || !visited.insert(pos) {
                return Err(invalid("некоректна або повторна сторінка індексу"));
            }
            self.read(object, u64::from(pos), &mut page)?;
            if u16_at(&page, 0) & 2 == 0 {
                let count = usize::from(u16_at(&page, 2));
                if count == 0 || 12 + count * (length + 8) > PAGE {
                    return Err(invalid("некоректний вузол індексу"));
                }
                for (_, child) in node_entries(&page, length).into_iter().rev() {
                    pending.push(child);
                }
                continue;
            }
            for key in leaf_entries(&page, length)? {
                if last.as_ref().is_some_and(|prev| prev >= &key) {
                    return Err(invalid("порушений порядок ключів"));
                }
                let n = key.1 as usize;
                if states.get(n) != Some(&1) {
                    return Err(invalid("повторний або відсутній запис в індексі"));
                }
                states[n] = 2;
                last = Some(key);
            }
        }
        for state in states {
            if *state == 1 {
                return Err(invalid("індекс не містить живого запису"));
            }
            if *state == 2 {
                *state = 1;
            }
        }
        Ok(())
    }
}
