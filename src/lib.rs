#![forbid(unsafe_code)]

pub mod error;
pub mod reader;
pub mod writer;

pub use error::XdrError;
pub use reader::XdrReader;
pub use writer::XdrWriter;
