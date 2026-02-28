#![forbid(unsafe_code)]

use core::fmt;

#[derive(Debug)]
pub enum XdrError {
    UnexpectedEof,
    InvalidData(&'static str),
}

impl fmt::Display for XdrError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            XdrError::UnexpectedEof => write!(f, "unexpected end of input"),
            XdrError::InvalidData(msg) => write!(f, "invalid data: {msg}"),
        }
    }
}

impl std::error::Error for XdrError {}

pub struct XdrReader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> XdrReader<'a> {
    pub fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    pub fn position(&self) -> usize {
        self.pos
    }

    pub fn remaining(&self) -> usize {
        self.buf.len().saturating_sub(self.pos)
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], XdrError> {
        if self.remaining() < n {
            return Err(XdrError::UnexpectedEof);
        }
        let start = self.pos;
        self.pos += n;
        Ok(&self.buf[start..start + n])
    }

    fn align4(&mut self) {
        let pad = (4 - (self.pos % 4)) % 4;
        self.pos += pad;
    }

    pub fn read_i32(&mut self) -> Result<i32, XdrError> {
        let bytes = self.take(4)?;
        Ok(i32::from_be_bytes(bytes.try_into().unwrap()))
    }

    pub fn read_u32(&mut self) -> Result<u32, XdrError> {
        let bytes = self.take(4)?;
        Ok(u32::from_be_bytes(bytes.try_into().unwrap()))
    }

    pub fn read_enum(&mut self) -> Result<i32, XdrError> {
        self.read_i32()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_read_u32() {
        let buf = 0x1234_5678u32.to_be_bytes();

        let mut reader = XdrReader::new(&buf);

        let value = reader.read_u32().unwrap();

        assert_eq!(value, 0x1234_5678);
        assert_eq!(reader.remaining(), 0);
    }

    #[test]
    fn test_read_u32_boundaries_sequential() {
        let mut buf = Vec::new();
        buf.extend_from_slice(&u32::MIN.to_be_bytes());
        buf.extend_from_slice(&u32::MAX.to_be_bytes());

        let mut reader = XdrReader::new(&buf);

        assert_eq!(reader.read_u32().unwrap(), u32::MIN);
        assert_eq!(reader.read_u32().unwrap(), u32::MAX);
        assert_eq!(reader.remaining(), 0);
    }

    #[test]
    fn test_enum() {
        let buf = 0x1i32.to_be_bytes();

        let mut reader = XdrReader::new(&buf);

        let value = reader.read_enum().unwrap();

        assert_eq!(value, 0x01);
        assert_eq!(reader.remaining(), 0);
    }
}
