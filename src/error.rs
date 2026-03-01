#![forbid(unsafe_code)]

use core::fmt;

#[derive(Debug)]
pub enum XdrError {
    UnexpectedEof,
    InvalidData(&'static str),
    InvalidBoolean(i32),
    InvalidPadding,
    LengthOverflow,
    InvalidUtf8(std::string::FromUtf8Error),
}

impl fmt::Display for XdrError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            XdrError::UnexpectedEof => write!(f, "unexpected end of input"),
            XdrError::InvalidData(msg) => write!(f, "invalid data: {msg}"),
            XdrError::InvalidBoolean(msg) => write!(f, "invalid boolean: {msg}"),
            XdrError::InvalidPadding => write!(f, "invalid padding"),
            XdrError::LengthOverflow => write!(f, "length overflow"),
            XdrError::InvalidUtf8(msg) => write!(f, "invalid UTF-8: {msg}"),
        }
    }
}

impl std::error::Error for XdrError {}
