//! A small error type that keeps the Windows error code around.

use std::fmt;

/// Something went wrong.
#[derive(Debug)]
pub struct Error {
    pub what: String,
    pub code: Option<u32>,
}

impl Error {
    pub fn new(what: impl Into<String>) -> Error {
        Error {
            what: what.into(),
            code: None,
        }
    }

    pub fn with_code(what: impl Into<String>, code: u32) -> Error {
        Error {
            what: what.into(),
            code: Some(code),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.code {
            Some(code) => write!(f, "{} (Windows error {code})", self.what),
            None => f.write_str(&self.what),
        }
    }
}

impl std::error::Error for Error {}

/// A Windows error becomes an error of ours.
impl From<windows::core::Error> for Error {
    fn from(error: windows::core::Error) -> Error {
        Error::with_code(error.message().to_string(), error.code().0 as u32)
    }
}

/// The result of a platform call.
pub type Result<T> = std::result::Result<T, Error>;

/// Build an error from the last Windows error code.
pub fn win_err(what: &str) -> Error {
    Error::with_code(what, unsafe { windows::Win32::Foundation::GetLastError().0 })
}
