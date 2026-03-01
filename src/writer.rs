#![forbid(unsafe_code)]

use crate::XdrError;

pub struct XdrWriter {
    buf: Vec<u8>,
    max_len: usize,
}

impl XdrWriter {
    /// Conservative default.
    pub const DEFAULT_MAX_LEN: usize = 16 * 1024 * 1024; // 16 MiB
    /// Practical cap for now.
    pub const MAX_MAX_LEN: usize = 64 * 1024 * 1024; // 64 MiB

    pub fn new() -> Self {
        Self {
            buf: Vec::new(),
            max_len: Self::DEFAULT_MAX_LEN,
        }
    }

    /// Create with preallocated capacity and an explicit max_len (clamped to MAX_MAX_LEN).
    /// Note: capacity is also clamped so we never preallocate above the allowed maximum.
    pub fn with_capacity(cap: usize, max_len: usize) -> Self {
        let max_len = max_len.min(Self::MAX_MAX_LEN);
        let cap = cap.min(max_len);

        Self {
            buf: Vec::with_capacity(cap),
            max_len,
        }
    }

    fn ensure_capacity_for(&self, add: usize) -> Result<(), XdrError> {
        let attempted = self
            .buf
            .len()
            .checked_add(add)
            .ok_or(XdrError::LengthOverflow)?;
        if attempted > self.max_len {
            return Err(XdrError::BufferTooLarge {
                attempted,
                max: self.max_len,
            });
        }
        Ok(())
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.buf
    }

    pub fn into_inner(self) -> Vec<u8> {
        self.buf
    }

    pub fn len(&self) -> usize {
        self.buf.len()
    }

    // 4.1.  Integer
    pub fn write_i32(&mut self, value: i32) -> Result<(), XdrError> {
        self.ensure_capacity_for(4)?;
        self.buf.extend_from_slice(&value.to_be_bytes());
        Ok(())
    }

    // 4.2.  Unsigned Integer
    pub fn write_u32(&mut self, value: u32) -> Result<(), XdrError> {
        self.ensure_capacity_for(4)?;
        self.buf.extend_from_slice(&value.to_be_bytes());
        Ok(())
    }

    // 4.3.  Enumeration
    // XDR enums are encoded as 32-bit signed integers (RFC 4506 §4.3).
    // Use write_i32() to encode enum values.

    // 4.4.  Boolean
    pub fn write_boolean(&mut self, value: bool) -> Result<(), XdrError> {
        self.write_i32(value as i32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // 4.1.  Integer
    #[test]
    fn test_write_i32_boundaries() {
        let mut writer = XdrWriter::new();

        writer.write_i32(i32::MIN).unwrap();
        writer.write_i32(i32::MAX).unwrap();

        let mut expected = Vec::new();
        expected.extend_from_slice(&i32::MIN.to_be_bytes());
        expected.extend_from_slice(&i32::MAX.to_be_bytes());

        assert_eq!(writer.as_bytes(), expected);
    }

    // 4.2.  Unsigned Integer
    #[test]
    fn test_write_u32_boundaries() {
        let mut writer = XdrWriter::new();

        writer.write_u32(u32::MIN).unwrap();
        writer.write_u32(u32::MAX).unwrap();

        let mut expected = Vec::new();
        expected.extend_from_slice(&u32::MIN.to_be_bytes());
        expected.extend_from_slice(&u32::MAX.to_be_bytes());

        assert_eq!(writer.as_bytes(), expected);
    }

    // 4.3.  Enumeration
    // XDR enums are encoded as 32-bit signed integers (RFC 4506 §4.3).
    // Use write_i32() to encode enum values.

    // 4.4.  Boolean
    #[test]
    fn test_write_bolean() {
        let mut writer = XdrWriter::new();

        writer.write_boolean(true).unwrap();
        writer.write_boolean(false).unwrap();

        let mut expected = Vec::new();
        expected.extend_from_slice(&1i32.to_be_bytes());
        expected.extend_from_slice(&0i32.to_be_bytes());

        assert_eq!(writer.as_bytes(), expected);
    }
}
