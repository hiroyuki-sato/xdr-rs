#![forbid(unsafe_code)]

use crate::XdrError;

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

    #[allow(dead_code)]
    fn align4(&mut self) {
        let pad = (4 - (self.pos % 4)) % 4;
        self.pos += pad;
    }

    // 4.1.  Integer
    pub fn read_i32(&mut self) -> Result<i32, XdrError> {
        let bytes = self.take(4)?;
        Ok(i32::from_be_bytes(bytes.try_into().unwrap()))
    }

    // 4.2.  Unsigned Integer
    pub fn read_u32(&mut self) -> Result<u32, XdrError> {
        let bytes = self.take(4)?;
        Ok(u32::from_be_bytes(bytes.try_into().unwrap()))
    }

    // 4.3.  Enumeration
    pub fn read_enum(&mut self) -> Result<i32, XdrError> {
        self.read_i32()
    }

    // 4.4.  Boolean
    pub fn read_boolean(&mut self) -> Result<bool, XdrError> {
        let v = self.read_enum()?;
        match v {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(XdrError::InvalidBoolean(v)),
        }
    }

    // 4.5.  Hyper Integer and Unsigned Hyper Integer
    pub fn read_i64(&mut self) -> Result<i64, XdrError> {
        let bytes = self.take(8)?;
        Ok(i64::from_be_bytes(bytes.try_into().unwrap()))
    }

    pub fn read_u64(&mut self) -> Result<u64, XdrError> {
        let bytes = self.take(8)?;
        Ok(u64::from_be_bytes(bytes.try_into().unwrap()))
    }

    // 4.6.  Floating-Point
    pub fn read_f32(&mut self) -> Result<f32, XdrError> {
        let bytes = self.take(4)?;
        Ok(f32::from_be_bytes(bytes.try_into().unwrap()))
    }
    // 4.7.  Double-Precision Floating-Point (TODO)
    // 4.8.  Quadruple-Precision Floating-Point (TODO)

    // 4.9.  Fixed-Length Opaque Data
    pub fn read_fixed_opaque(&mut self, n: usize) -> Result<Vec<u8>, XdrError> {
        // XDR: fixed-length opaque is padded with 0..3 zero bytes to a multiple of 4 bytes.
        // RFC 4506 §4.9
        let total = (n + 3) & !3; // round up to multiple of 4

        let buf = self.take(total)?; // returns something like &[u8]

        // Verify padding bytes are zero
        for &b in &buf[n..total] {
            if b != 0 {
                //return Err(XdrError::InvalidPadding);
                // Temporary: tolerate non-zero padding for interoperability
                eprintln!("Warning: non-zero padding in fixed opaque: {:02x}", b);
                break;
            }
        }

        Ok(buf[..n].to_vec())
    }

    // 4.10.  Variable-Length Opaque Data
    pub fn read_opaque(&mut self) -> Result<Vec<u8>, XdrError> {
        let len_u32 = self.read_u32()?;
        let len = usize::try_from(len_u32).map_err(|_| XdrError::LengthOverflow)?;
        self.read_fixed_opaque(len)
    }

    // 4.11.  String
    pub fn read_string(&mut self) -> Result<String, XdrError> {
        let len_u32 = self.read_u32()?;
        let len = usize::try_from(len_u32).map_err(|_| XdrError::LengthOverflow)?;
        let bytes = self.read_fixed_opaque(len)?;
        String::from_utf8(bytes).map_err(|e| XdrError::InvalidUtf8(e))
    }

    // 4.12.  Fixed-Length Array
    pub fn read_fixed_array<T, F>(&mut self, n: usize, mut read_elem: F) -> Result<Vec<T>, XdrError>
    where
        F: FnMut(&mut Self) -> Result<T, XdrError>,
    {
        let mut v = Vec::with_capacity(n);
        for _ in 0..n {
            v.push(read_elem(self)?);
        }
        Ok(v)
    }

    // 4.13.  Variable-Length Array
    pub fn read_array<T, F>(&mut self, read_elem: F) -> Result<Vec<T>, XdrError>
    where
        F: FnMut(&mut Self) -> Result<T, XdrError>,
    {
        let len_u32 = self.read_u32()?;
        let len = usize::try_from(len_u32).map_err(|_| XdrError::LengthOverflow)?;
        self.read_fixed_array(len, read_elem)
    }

    // 4.14. Struct
    pub fn read_struct<T, F>(&mut self, f: F) -> Result<T, XdrError>
    where
        F: FnOnce(&mut Self) -> Result<T, XdrError>,
    {
        f(self)
    }

    // 4.15.  Discriminated Union
    // XDR 4.15 Discriminated Union is handled by combining existing reader functions
    // (read_i32/read_u32 + match on the discriminant + arm-specific decoders).
    // No dedicated union API is required.

    // XDR 4.16 (Void), 4.17 (Constant), and 4.18 (Typedef)
    // do not require dedicated implementation.
    // Void encodes no data, Constant defines no data on the wire,

    // 4.19.  Optional-Data
    pub fn read_optional<T, F>(&mut self, mut read_elem: F) -> Result<Option<T>, XdrError>
    where
        F: FnMut(&mut Self) -> Result<T, XdrError>,
    {
        let present = self.read_boolean()?;
        if present {
            Ok(Some(read_elem(self)?))
        } else {
            Ok(None)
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
    fn test_read_i32_boundaries_sequential() {
        let mut buf = Vec::new();
        buf.extend_from_slice(&i32::MIN.to_be_bytes());
        buf.extend_from_slice(&i32::MAX.to_be_bytes());

        let mut reader = XdrReader::new(&buf);

        assert_eq!(reader.read_i32().unwrap(), i32::MIN);
        assert_eq!(reader.read_i32().unwrap(), i32::MAX);
        assert_eq!(reader.remaining(), 0);
    }

    // 4.2.  Unsigned Integer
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

    // 4.3.  Enumeration
    #[test]
    fn test_enum() {
        let buf = 0x1i32.to_be_bytes();

        let mut reader = XdrReader::new(&buf);

        let value = reader.read_enum().unwrap();

        assert_eq!(value, 0x01);
        assert_eq!(reader.remaining(), 0);
    }

    // 4.4.  Boolean
    #[test]
    fn test_boolean() {
        let mut buf = Vec::new();
        buf.extend_from_slice(&0x1i32.to_be_bytes());
        buf.extend_from_slice(&0x0i32.to_be_bytes());

        let mut reader = XdrReader::new(&buf);

        assert_eq!(reader.read_boolean().unwrap(), true);
        assert_eq!(reader.read_boolean().unwrap(), false);
        assert_eq!(reader.remaining(), 0);
    }

    #[test]
    fn test_invalid_boolean() {
        let mut buf = Vec::new();
        buf.extend_from_slice(&3i32.to_be_bytes());

        let mut reader = XdrReader::new(&buf);

        let result = reader.read_boolean();

        assert!(result.is_err());

        match result {
            Err(XdrError::InvalidBoolean(v)) => {
                assert_eq!(v, 3);
            }
            _ => panic!("expected InvalidBoolean error"),
        }
    }

    // 4.5.  Hyper Integer and Unsigned Hyper Integer
    #[test]
    fn test_read_i64_boundaries_sequential() {
        let mut buf = Vec::new();
        buf.extend_from_slice(&i64::MIN.to_be_bytes());
        buf.extend_from_slice(&i64::MAX.to_be_bytes());

        let mut reader = XdrReader::new(&buf);

        assert_eq!(reader.read_i64().unwrap(), i64::MIN);
        assert_eq!(reader.read_i64().unwrap(), i64::MAX);
        assert_eq!(reader.remaining(), 0);
    }

    #[test]
    fn test_read_u64_boundaries_sequential() {
        let mut buf = Vec::new();
        buf.extend_from_slice(&u64::MIN.to_be_bytes());
        buf.extend_from_slice(&u64::MAX.to_be_bytes());

        let mut reader = XdrReader::new(&buf);

        assert_eq!(reader.read_u64().unwrap(), u64::MIN);
        assert_eq!(reader.read_u64().unwrap(), u64::MAX);
        assert_eq!(reader.remaining(), 0);
    }

    // 4.6.  Floating-Point
    fn assert_f32_close(a: f32, b: f32, rel_tol: f32, abs_tol: f32) {
        if a.is_nan() && b.is_nan() {
            return;
        }

        let diff = (a - b).abs();

        if diff <= abs_tol {
            return;
        }

        let largest = a.abs().max(b.abs());

        assert!(
            diff <= largest * rel_tol,
            "left: {a}, right: {b}, diff: {diff}"
        );
    }

    #[test]
    fn test_read_f32_boundaries_sequential() {
        let mut buf = Vec::new();
        buf.extend_from_slice(&1.0f32.to_be_bytes());
        buf.extend_from_slice(&(-1.0f32).to_be_bytes());

        let mut reader = XdrReader::new(&buf);

        assert_f32_close(reader.read_f32().unwrap(), 1.0, 1e-6, 1e-6);
        assert_f32_close(reader.read_f32().unwrap(), -1.0, 1e-6, 1e-6);
        assert_eq!(reader.remaining(), 0);
    }

    // 4.7.  Double-Precision Floating-Point (TODO)
    // 4.8.  Quadruple-Precision Floating-Point (TODO)

    // 4.9.  Fixed-Length Opaque Data
    #[test]
    fn test_read_fixed_opaque() {
        let mut buf = Vec::new();

        buf.extend_from_slice(b"abcde");

        buf.extend_from_slice(&[0, 0, 0]);

        let mut reader = XdrReader::new(&buf);

        let data = reader.read_fixed_opaque(5).unwrap();

        assert_eq!(data, b"abcde");
        assert_eq!(reader.remaining(), 0);
    }

    #[test]
    #[ignore] // Linux nfsd sends non-zero padding for fixed opaque, so temporarily ignore this test. (5.14.0-611.45.1.el9_7.x86_64)
    fn test_read_invalid_padding_fixed_opaque() {
        let mut buf = Vec::new();

        buf.extend_from_slice(b"abcde");

        buf.extend_from_slice(&[1, 2, 3]);

        let mut reader = XdrReader::new(&buf);

        let result = reader.read_fixed_opaque(5);

        assert!(result.is_err());

        assert!(matches!(result, Err(XdrError::InvalidPadding)));
        assert_eq!(reader.remaining(), 0);
    }

    // 4.10.  Variable-Length Opaque Data
    #[test]
    fn test_read_opaque() {
        let mut buf = Vec::new();

        buf.extend_from_slice(&5u32.to_be_bytes());
        buf.extend_from_slice(b"abcde");
        buf.extend_from_slice(&[0, 0, 0]);

        let mut reader = XdrReader::new(&buf);

        let data = reader.read_opaque().unwrap();

        assert_eq!(data, b"abcde");
        assert_eq!(reader.remaining(), 0);
    }

    // 4.11.  String
    #[test]
    fn test_read_string() {
        const AIUEO_UTF8: &[u8] = &[
            0xE3, 0x81, 0x82, // a
            0xE3, 0x81, 0x84, // i
            0xE3, 0x81, 0x86, // u
            0xE3, 0x81, 0x88, // e
            0xE3, 0x81, 0x8A, // o
        ];

        let mut buf = Vec::new();
        buf.extend_from_slice(&(AIUEO_UTF8.len() as u32).to_be_bytes());
        buf.extend_from_slice(AIUEO_UTF8);

        let pad = (4 - (AIUEO_UTF8.len() % 4)) % 4;
        buf.extend_from_slice(&vec![0u8; pad]);

        let mut reader = XdrReader::new(&buf);

        let got = reader.read_string().unwrap();

        let expected = String::from_utf8(AIUEO_UTF8.to_vec()).unwrap();

        assert_eq!(got, expected);
        assert_eq!(reader.remaining(), 0);
    }

    // 4.12.  Fixed-Length Array
    #[test]
    fn test_fixed_array() {
        let mut buf = Vec::new();

        buf.extend_from_slice(&123456u32.to_be_bytes());
        buf.extend_from_slice(&555555u32.to_be_bytes());
        buf.extend_from_slice(&999999u32.to_be_bytes());

        let mut reader = XdrReader::new(&buf);

        let u32_array = reader.read_fixed_array(3, |r| r.read_u32()).unwrap();

        let expected = vec![123456u32, 555555u32, 999999u32];

        assert_eq!(u32_array, expected);
        assert_eq!(reader.remaining(), 0);
    }

    // 4.13.  Variable-Length Array
    #[test]
    fn test_array() {
        let mut buf = Vec::new();

        buf.extend_from_slice(&3u32.to_be_bytes());
        buf.extend_from_slice(&123456u32.to_be_bytes());
        buf.extend_from_slice(&555555u32.to_be_bytes());
        buf.extend_from_slice(&999999u32.to_be_bytes());

        let mut reader = XdrReader::new(&buf);

        let u32_array = reader.read_array(|r| r.read_u32()).unwrap();

        let expected = vec![123456u32, 555555u32, 999999u32];

        assert_eq!(u32_array, expected);
        assert_eq!(reader.remaining(), 0);
    }

    // 4.14.  Struct
    #[derive(Debug, PartialEq)]
    struct DummyPerson {
        id: u32,
        name: String,
    }

    fn read_person(r: &mut XdrReader) -> Result<DummyPerson, XdrError> {
        let id = r.read_u32()?;
        let name = r.read_string()?;
        Ok(DummyPerson { id, name })
    }

    #[test]
    fn test_read_struct() {
        let mut buf = Vec::new();

        buf.extend_from_slice(&123u32.to_be_bytes()); // id

        buf.extend_from_slice(&3u32.to_be_bytes()); // name length
        buf.extend_from_slice(b"bob");
        buf.extend_from_slice(&[0u8; 1]); // padding

        let mut reader = XdrReader::new(&buf);

        let got = reader.read_struct(read_person).unwrap();
        let expected = DummyPerson {
            id: 123,
            name: "bob".to_string(),
        };

        assert_eq!(got, expected);
        assert_eq!(reader.remaining(), 0);
    }

    // 4.15.  Discriminated Union
    // XDR 4.15 Discriminated Union is handled by combining existing reader functions
    // (read_i32/read_u32 + match on the discriminant + arm-specific decoders).
    // No dedicated union API is required.

    // XDR 4.16 (Void), 4.17 (Constant), and 4.18 (Typedef)
    // do not require dedicated implementation.
    // Void encodes no data, Constant defines no data on the wire,
    // and Typedef is only a type alias with no impact on encoding.

    // 4.19.  Optional-Data
    #[test]
    fn test_read_optional() {
        let mut buf = Vec::new();

        buf.extend_from_slice(&1u32.to_be_bytes()); // true

        buf.extend_from_slice(&12345u32.to_be_bytes()); // name length

        let mut reader = XdrReader::new(&buf);

        let val = reader.read_optional(|r| r.read_u32()).unwrap();

        assert_eq!(val, Some(12345u32));
        assert_eq!(reader.remaining(), 0);
    }
    #[test]
    fn test_read_optional_none() {
        let mut buf = Vec::new();

        buf.extend_from_slice(&0u32.to_be_bytes()); // false

        let mut reader = XdrReader::new(&buf);

        let val = reader.read_optional(|r| r.read_u32()).unwrap();

        assert_eq!(val, None);
        assert_eq!(reader.remaining(), 0);
    }

    // XDR 4.20 (Areas for Future Enhancement) does not define
    // any concrete data types or encoding rules.
    // It describes potential future extensions only,
    // therefore no implementation is required.
}
