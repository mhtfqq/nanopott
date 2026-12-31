use std::path::PathBuf;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum NanopottError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Image decode/encode error: {0}")]
    Image(String),

    #[error("Serialization error: {0}")]
    Serde(#[from] serde_json::Error),

    #[error("Output folder is not configured yet")]
    OutputDirNotSet,

    #[error("Path does not exist: {0}")]
    PathNotFound(PathBuf),

    #[error("Lossless codec error ({codec}): {message}")]
    Codec { codec: String, message: String },

    #[error("Archive format error: {0}")]
    Archive(String),

    #[error("Integrity check failed for '{entry}': expected {expected}, got {actual}")]
    IntegrityMismatch {
        entry: String,
        expected: String,
        actual: String,
    },

    #[error("Operation was cancelled")]
    Cancelled,

    #[error("Nothing to undo")]
    NothingToUndo,
}

pub type Result<T> = std::result::Result<T, NanopottError>;
