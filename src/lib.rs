#![forbid(unsafe_code)]

pub mod error;
pub mod reader;

pub use error::XdrError;
pub use reader::XdrReader;
