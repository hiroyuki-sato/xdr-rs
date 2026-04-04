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

    fn put_fixed<const N: usize>(&mut self, bytes: [u8; N]) -> Result<(), XdrError> {
        self.ensure_capacity_for(N)?;
        self.buf.extend_from_slice(&bytes);
        Ok(())
    }

    #[allow(dead_code)]
    fn put_bytes(&mut self, bytes: &[u8]) -> Result<(), XdrError> {
        let len = bytes.len();
        if len % 4 != 0 {
            return Err(XdrError::UnalignedWrite { len });
        }
        self.ensure_capacity_for(len)?;
        self.buf.extend_from_slice(bytes);
        Ok(())
    }

    fn put_bytes_padded4(&mut self, bytes: &[u8]) -> Result<(), XdrError> {
        let len = bytes.len();
        let pad = (4 - (len % 4)) % 4;
        let total = len + pad;

        self.ensure_capacity_for(total)?;
        self.buf.extend_from_slice(bytes);

        if pad != 0 {
            self.buf.extend_from_slice(&[0u8; 3][..pad]);
        }

        Ok(())
    }

    // 4.1.  Integer
    pub fn write_i32(&mut self, value: i32) -> Result<(), XdrError> {
        self.put_fixed(value.to_be_bytes())
    }

    // 4.2.  Unsigned Integer
    pub fn write_u32(&mut self, value: u32) -> Result<(), XdrError> {
        self.put_fixed(value.to_be_bytes())
    }

    // 4.3.  Enumeration
    // XDR enums are encoded as 32-bit signed integers (RFC 4506 §4.3).
    // Use write_i32() to encode enum values.

    // 4.4.  Boolean
    pub fn write_boolean(&mut self, value: bool) -> Result<(), XdrError> {
        self.write_i32(value as i32)
    }

    // 4.5.  Hyper Integer and Unsigned Hyper Integer
    pub fn write_i64(&mut self, value: i64) -> Result<(), XdrError> {
        self.put_fixed(value.to_be_bytes())
    }

    pub fn write_u64(&mut self, value: u64) -> Result<(), XdrError> {
        self.put_fixed(value.to_be_bytes())
    }

    // XDR Sections 4.6–4.8 (Floating-Point types: float, double, quadruple)
    // are not implemented.
    //
    // NFSv4 does not use floating-point types in its protocol definitions.
    // Therefore, support for XDR floating-point encoding/decoding is omitted.

    // 4.9.  Fixed-Length Opaque Data
    pub fn write_fixed_opaque(&mut self, bytes: &[u8]) -> Result<(), XdrError> {
        self.put_bytes_padded4(bytes)
    }

    // 4.10.  Variable-Length Opaque Data
    pub fn write_opaque(&mut self, bytes: &[u8]) -> Result<(), XdrError> {
        let len = bytes.len();
        let len_u32 = u32::try_from(len).map_err(|_| XdrError::LengthOverflow)?;

        self.write_u32(len_u32)?;
        self.put_bytes_padded4(bytes)
    }

    // 4.11.  String
    pub fn write_string(&mut self, str: &str) -> Result<(), XdrError> {
        let str_vec = &str.as_bytes();

        let len = str_vec.len();
        let len_u32 = u32::try_from(len).map_err(|_| XdrError::LengthOverflow)?;

        self.write_u32(len_u32)?;
        self.put_bytes_padded4(&str.as_bytes())
    }

    // 4.12.  Fixed-Length Array
    pub fn write_fixed_array<T, F>(
        &mut self,
        elems: &[T],
        mut write_elem: F,
    ) -> Result<(), XdrError>
    where
        F: FnMut(&mut Self, &T) -> Result<(), XdrError>,
    {
        for e in elems {
            write_elem(self, e)?;
        }
        Ok(())
    }

    // 4.13.  Variable-Length Array
    pub fn write_array<T, F>(&mut self, elems: &[T], write_elem: F) -> Result<(), XdrError>
    where
        F: FnMut(&mut Self, &T) -> Result<(), XdrError>,
    {
        let len_u32 = u32::try_from(elems.len()).map_err(|_| XdrError::LengthOverflow)?;
        self.write_u32(len_u32)?;
        self.write_fixed_array(elems, write_elem)
    }

    // 4.14.  Structure
    pub fn write_struct<F>(&mut self, f: F) -> Result<(), XdrError>
    where
        F: FnOnce(&mut Self) -> Result<(), XdrError>,
    {
        f(self)
    }

    // 4.15 Discriminated Union
    // XDR discriminated unions are encoded as a discriminant (int/unsigned/enum)
    // followed by the selected arm. For writing, this is handled by explicitly
    // writing the discriminant (write_i32/write_u32) and then encoding the
    // corresponding arm fields. No dedicated writer API is required.

    // 4.16 Void
    // Void encodes no data and therefore requires no writer implementation.

    // 4.17 Constant
    // Constant defines symbolic values only and has no representation on the wire.
    // No writer implementation is required.

    // 4.18 Typedef
    // Typedef is a type alias and does not affect wire encoding.
    // No dedicated writer implementation is required.

    // 4.19.  Optional-Data
    // TODO
    //
    // separate two methods.
    // write_optional_none(&mut self) -> Result<(), XdrError>
    // write_optional_some<T, F>(&mut self, value: &T, mut write_value: F) -> Result<(), XdrError>
    pub fn write_optional<T, F>(
        &mut self,
        value: Option<&T>,
        mut write_value: F,
    ) -> Result<(), XdrError>
    where
        F: FnMut(&mut Self, &T) -> Result<(), XdrError>,
    {
        match value {
            None => self.write_boolean(false),
            Some(v) => {
                self.write_boolean(true)?;
                write_value(self, v)
            }
        }
    }

    // XDR 4.20 (Areas for Future Enhancement) does not define
    // any concrete data types or encoding rules.
    // It describes potential future extensions only,
    // therefore no implementation is required.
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

    // 4.5.  Hyper Integer and Unsigned Hyper Integer
    #[test]
    fn test_write_i64_boundaries() {
        let mut writer = XdrWriter::new();

        writer.write_i64(i64::MIN).unwrap();
        writer.write_i64(i64::MAX).unwrap();

        let mut expected = Vec::new();
        expected.extend_from_slice(&i64::MIN.to_be_bytes());
        expected.extend_from_slice(&i64::MAX.to_be_bytes());

        assert_eq!(writer.as_bytes(), expected);
    }

    #[test]
    fn test_write_u64_boundaries() {
        let mut writer = XdrWriter::new();

        writer.write_u64(u64::MIN).unwrap();
        writer.write_u64(u64::MAX).unwrap();

        let mut expected = Vec::new();
        expected.extend_from_slice(&u64::MIN.to_be_bytes());
        expected.extend_from_slice(&u64::MAX.to_be_bytes());

        assert_eq!(writer.as_bytes(), expected);
    }

    // XDR Sections 4.6–4.8 (Floating-Point types: float, double, quadruple)
    // are not implemented.
    //
    // NFSv4 does not use floating-point types in its protocol definitions.
    // Therefore, support for XDR floating-point encoding/decoding is omitted.

    // 4.9.  Fixed-Length Opaque Data
    #[test]
    fn test_write_fixed_opaque() {
        let mut buf = Vec::new();
        buf.extend_from_slice(b"abcde");
        buf.extend_from_slice(&[0, 0, 0]);

        let mut writer = XdrWriter::new();
        writer.write_fixed_opaque(b"abcde").unwrap();

        assert_eq!(writer.as_bytes(), buf);
    }

    // 4.10.  Variable-Length Opaque Data
    #[test]
    fn test_write_opaque() {
        let mut buf = Vec::new();
        buf.extend_from_slice(&5u32.to_be_bytes());
        buf.extend_from_slice(b"abcde");
        buf.extend_from_slice(&[0, 0, 0]);

        let mut writer = XdrWriter::new();
        writer.write_opaque(b"abcde").unwrap();

        assert_eq!(writer.as_bytes(), buf);
    }

    // 4.11.  String
    const AIUEO_UTF8: &[u8] = &[
        0xE3, 0x81, 0x82, // a
        0xE3, 0x81, 0x84, // i
        0xE3, 0x81, 0x86, // u
        0xE3, 0x81, 0x88, // e
        0xE3, 0x81, 0x8A, // o
    ];

    #[test]
    fn test_string() {
        let str = String::from_utf8(AIUEO_UTF8.to_vec()).unwrap();

        let mut writer = XdrWriter::new();
        writer.write_string(&str).unwrap();

        let mut expected = Vec::new();
        expected.extend_from_slice(&15u32.to_be_bytes());
        expected.extend_from_slice(AIUEO_UTF8);

        expected.push(0x00);
        assert_eq!(writer.as_bytes(), expected);
    }

    // 4.12.  Fixed-Length Array
    #[test]
    fn test_fixed_array_u32() {
        let values: [u32; 3] = [u32::MIN, 0, u32::MAX];

        let mut writer = XdrWriter::new();
        writer
            .write_fixed_array(&values, |w, v| w.write_u32(*v))
            .unwrap();

        let mut expected = Vec::new();
        expected.extend_from_slice(&u32::MIN.to_be_bytes());
        expected.extend_from_slice(&0u32.to_be_bytes());
        expected.extend_from_slice(&u32::MAX.to_be_bytes());

        assert_eq!(writer.as_bytes(), expected);
    }

    // 4.13.  Variable-Length Array
    #[test]
    fn test_array_u32() {
        let values: [u32; 3] = [u32::MIN, 0, u32::MAX];

        let mut writer = XdrWriter::new();
        writer.write_array(&values, |w, v| w.write_u32(*v)).unwrap();

        let mut expected = Vec::new();
        expected.extend_from_slice(&3u32.to_be_bytes());
        expected.extend_from_slice(&u32::MIN.to_be_bytes());
        expected.extend_from_slice(&0u32.to_be_bytes());
        expected.extend_from_slice(&u32::MAX.to_be_bytes());

        assert_eq!(writer.as_bytes(), expected);
    }

    // 4.14.  Structure
    #[test]
    fn test_struct() {
        let mut writer = XdrWriter::new();

        writer
            .write_struct(|w| {
                w.write_u32(12345u32)?;
                w.write_string("bob")?;
                w.write_u64(99999u64)?;
                Ok(())
            })
            .unwrap();

        let mut expected = Vec::new();

        expected.extend_from_slice(&12345u32.to_be_bytes());
        expected.extend_from_slice(&(3u32).to_be_bytes());
        expected.extend_from_slice(b"bob");
        expected.push(0x00); // string padding
        expected.extend_from_slice(&99999u64.to_be_bytes());

        assert_eq!(writer.as_bytes(), expected);
    }

    // 4.15 Discriminated Union
    // XDR discriminated unions are encoded as a discriminant (int/unsigned/enum)
    // followed by the selected arm. For writing, this is handled by explicitly
    // writing the discriminant (write_i32/write_u32) and then encoding the
    // corresponding arm fields. No dedicated writer API is required.

    // 4.16 Void
    // Void encodes no data and therefore requires no writer implementation.

    // 4.17 Constant
    // Constant defines symbolic values only and has no representation on the wire.
    // No writer implementation is required.

    // 4.18 Typedef
    // Typedef is a type alias and does not affect wire encoding.
    // No dedicated writer implementation is required.

    // 4.19.  Optional-Data
    #[test]
    fn test_optional_true() {
        let mut writer = XdrWriter::new();

        let name = String::from("bob");
        writer
            .write_optional(Some(&name), |w, s| w.write_string(s))
            .unwrap();

        let mut expected = Vec::new();

        expected.extend_from_slice(&1u32.to_be_bytes()); // true
        expected.extend_from_slice(&3u32.to_be_bytes()); // length
        expected.extend_from_slice(b"bob");
        expected.push(0x00); // string padding

        assert_eq!(writer.as_bytes(), expected);
    }
    #[test]
    fn test_optional_false() {
        let mut writer = XdrWriter::new();
        //writer.write_optional(None::<u32>.as_ref(), |_, _v| Ok(())).unwrap();
        //writer.write_optional::<u32, _>(None, |w, v| w.write_u32(*v)).unwrap();
        writer.write_optional(None, |w, v| w.write_u32(*v)).unwrap();

        let mut expected = Vec::new();
        expected.extend_from_slice(&0u32.to_be_bytes()); // true

        assert_eq!(writer.as_bytes(), expected);
    }

    // XDR 4.20 (Areas for Future Enhancement) does not define
    // any concrete data types or encoding rules.
    // It describes potential future extensions only,
    // therefore no implementation is required.
}
