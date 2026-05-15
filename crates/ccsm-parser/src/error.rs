//! Error types returned by parser operations.

use std::path::PathBuf;

use thiserror::Error;

/// Error returned while reading Claude Code session files.
#[derive(Debug, Error)]
pub enum ParseError {
    /// An I/O operation failed while reading a session file.
    #[error("io error reading {path:?}: {source}")]
    Io {
        /// Path being read when the error occurred.
        path: PathBuf,
        /// Source I/O error.
        #[source]
        source: std::io::Error,
    },

    /// A line in a session file contained invalid UTF-8.
    #[error("invalid utf-8 in {path:?} at line {line}: {source}")]
    Utf8 {
        /// Path being read when the error occurred.
        path: PathBuf,
        /// One-based line number where invalid UTF-8 was encountered.
        line: usize,
        /// Source UTF-8 error.
        #[source]
        source: std::str::Utf8Error,
    },
}

/// Convenient result alias for parser operations.
pub type Result<T> = std::result::Result<T, ParseError>;
