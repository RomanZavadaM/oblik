//! Токени вивантаження: деревоподібна серіалізація з ознаками відкриття та закриття списку.
use std::io::{self, BufRead};

/// Найбільша довжина рядка, яку вважаємо правдоподібною (захист від пошкодженого файлу).
const MAX_CHARS: usize = 16 << 20;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// Токен без значення (лише відкриття чи закриття списку).
    Nothing,
    /// Ціле; парні коди 0x0C, 0x0E, 0x10 означають від'ємне.
    Int(i64),
    /// 1/10000 секунди від 01.01.0001.
    Date(u64),
    Uuid([u8; 16]),
    Text(String),
    Bytes(Vec<u8>),
    /// Ознака: наступний рядок є числом.
    NumberMark,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    /// Перед токеном закрити список.
    pub close: bool,
    /// Потім відкрити новий список; значення є його першим елементом.
    pub open: bool,
    pub value: Value,
}

pub struct Tokens<R> {
    input: R,
}

fn invalid(message: String) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

impl<R: BufRead> Tokens<R> {
    pub fn new(input: R) -> Self {
        Tokens { input }
    }

    fn fixed<const N: usize>(&mut self) -> io::Result<[u8; N]> {
        let mut b = [0; N];
        self.input.read_exact(&mut b)?;
        Ok(b)
    }

    fn length(&mut self, width: usize) -> io::Result<usize> {
        let mut b = [0; 8];
        self.input.read_exact(&mut b[..width])?;
        let n = u64::from_le_bytes(b) as usize;
        if n > MAX_CHARS {
            return Err(invalid(format!("Неправдоподібна довжина рядка: {n}")));
        }
        Ok(n)
    }

    fn bytes(&mut self, n: usize) -> io::Result<Vec<u8>> {
        let mut b = vec![0; n];
        self.input.read_exact(&mut b)?;
        Ok(b)
    }

    fn text(&mut self, width: usize) -> io::Result<Value> {
        let n = self.length(width)?;
        let raw = self.bytes(n * 2)?;
        let units: Vec<u16> = raw
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .collect();
        Ok(Value::Text(String::from_utf16_lossy(&units)))
    }

    fn token(&mut self, first: u8) -> io::Result<Token> {
        let kind = first & 0x1f;
        let value = match kind {
            0x00 => Value::Nothing,
            0x01..=0x0a => Value::Int(i64::from(kind - 1)),
            0x0b => Value::Int(i64::from(self.fixed::<1>()?[0])),
            0x0c => Value::Int(-i64::from(self.fixed::<1>()?[0])),
            0x0d => Value::Int(i64::from(u16::from_le_bytes(self.fixed()?))),
            0x0e => Value::Int(-i64::from(u16::from_le_bytes(self.fixed()?))),
            0x0f => Value::Int(i64::from(u32::from_le_bytes(self.fixed()?))),
            0x10 => Value::Int(-i64::from(u32::from_le_bytes(self.fixed()?))),
            0x11 => Value::Date(u64::from_le_bytes(self.fixed()?)),
            0x15 => Value::Uuid(self.fixed()?),
            0x16 => Value::NumberMark,
            0x17 => self.text(1)?,
            0x18 => self.text(2)?,
            0x19 => self.text(4)?,
            0x1a => {
                let n = self.length(1)?;
                Value::Bytes(self.bytes(n)?)
            }
            _ => return Err(invalid(format!("Невідомий тип токена: {first:#04x}"))),
        };
        Ok(Token {
            close: first & 0x20 != 0,
            open: first & 0x40 != 0,
            value,
        })
    }
}

impl<R: BufRead> Iterator for Tokens<R> {
    type Item = io::Result<Token>;

    fn next(&mut self) -> Option<Self::Item> {
        let first = match self.input.fill_buf() {
            Ok([]) => return None,
            Ok(buffer) => buffer[0],
            Err(e) => return Some(Err(e)),
        };
        self.input.consume(1);
        Some(self.token(first))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(data: &[u8]) -> io::Result<Vec<Token>> {
        Tokens::new(data).collect()
    }

    #[test]
    fn values_and_list_flags() {
        let mut data = vec![0x41, 0x0d, 0x34, 0x12, 0x17, 2];
        data.extend("Ян".encode_utf16().flat_map(u16::to_le_bytes));
        data.extend([0x1a, 3, b'a', b'b', b'c', 0x20]);
        let t = read(&data).unwrap();
        assert!(t[0].open && !t[0].close);
        assert_eq!(t[0].value, Value::Int(0));
        assert_eq!(t[1].value, Value::Int(0x1234));
        assert_eq!(t[2].value, Value::Text("Ян".into()));
        assert_eq!(t[3].value, Value::Bytes(b"abc".to_vec()));
        assert!(t[4].close);
        assert_eq!(t[4].value, Value::Nothing);
    }

    #[test]
    fn even_integer_codes_are_negative() {
        let t = read(&[0x0b, 5, 0x0c, 5, 0x10, 0xa0, 0x86, 1, 0]).unwrap();
        let v: Vec<_> = t.into_iter().map(|t| t.value).collect();
        assert_eq!(v, [Value::Int(5), Value::Int(-5), Value::Int(-100_000)]);
    }

    #[test]
    fn broken_input_is_an_error() {
        assert!(read(&[0x1f]).is_err());
        assert!(read(&[0x11, 1, 2]).is_err());
        assert!(read(&[0x19, 0xff, 0xff, 0xff, 0xff]).is_err());
    }
}
