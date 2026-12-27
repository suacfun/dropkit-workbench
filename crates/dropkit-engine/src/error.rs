use serde::{Deserialize, Serialize};
use std::io;

pub type Result<T> = std::result::Result<T, Problem>;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Code {
    InvalidInput,
    ClipboardFormat,
    UnsupportedFormat,
    FileNotFound,
    PermissionDenied,
    OutputConflict,
    DiskFull,
    EngineNotFound,
    EngineExecutionFailed,
    CorruptedFile,
    ResourceLimitExceeded,
    Cancelled,
    InternalError,
    Changed,
    Encrypted,
    Signed,
    Animation,
    Transparency,
    ColorProfile,
    Timeout,
    Interrupted,
    Incompatible,
    Unavailable,
    Unauthorized,
    Busy,
    PartialCommit,
}

#[derive(Clone, Debug, Serialize, Deserialize, thiserror::Error)]
#[error("{code:?} ({detail})")]
pub struct Problem {
    pub code: Code,
    pub detail: String,
    pub retryable: bool,
}

impl Problem {
    pub fn new(code: Code, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into().chars().take(600).collect(),
            retryable: !matches!(
                code,
                Code::InvalidInput
                    | Code::UnsupportedFormat
                    | Code::Animation
                    | Code::Incompatible
                    | Code::Unauthorized
            ),
        }
    }
    pub fn invalid(detail: impl Into<String>) -> Self {
        Self::new(Code::InvalidInput, detail)
    }
    pub fn limit(detail: impl Into<String>) -> Self {
        Self::new(Code::ResourceLimitExceeded, detail)
    }
}

impl From<io::Error> for Problem {
    fn from(e: io::Error) -> Self {
        use io::ErrorKind::*;
        let code = match e.kind() {
            NotFound => Code::FileNotFound,
            PermissionDenied => Code::PermissionDenied,
            AlreadyExists => Code::OutputConflict,
            StorageFull => Code::DiskFull,
            InvalidInput => Code::InvalidInput,
            InvalidData | UnexpectedEof => Code::CorruptedFile,
            OutOfMemory => Code::ResourceLimitExceeded,
            TimedOut => Code::Timeout,
            _ if matches!(e.raw_os_error(), Some(32 | 33)) => Code::Busy,
            _ if matches!(e.raw_os_error(), Some(39 | 112)) => Code::DiskFull,
            _ => Code::InternalError,
        };
        Self::new(code, e.to_string())
    }
}
impl From<image::ImageError> for Problem {
    fn from(e: image::ImageError) -> Self {
        match e {
            image::ImageError::IoError(err) => err.into(),
            image::ImageError::Limits(_) => Self::limit("image decoder"),
            image::ImageError::Unsupported(_) => Self::new(Code::UnsupportedFormat, e.to_string()),
            _ => Self::new(Code::CorruptedFile, e.to_string()),
        }
    }
}
impl From<rusqlite::Error> for Problem {
    fn from(e: rusqlite::Error) -> Self {
        let code = if e.sqlite_error_code() == Some(rusqlite::ErrorCode::DiskFull) {
            Code::DiskFull
        } else {
            Code::InternalError
        };
        Self::new(code, format!("SQLite: {e}"))
    }
}
impl From<serde_json::Error> for Problem {
    fn from(e: serde_json::Error) -> Self {
        Self::invalid(e.to_string())
    }
}
