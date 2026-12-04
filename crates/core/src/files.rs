//! Cheap probes before a file is opened in the diff overlay.
//!
//! The overlay must refuse to read a huge file and must not render a binary as
//! text (R19, R21, D44). The probe reads at most the first eight kibibytes, so
//! a three-mebibyte file costs a `stat` and one small read, not three megabytes
//! of memory.

use std::fmt;
use std::path::Path;

/// The largest file the overlay will open (D44).
pub const MAX_FILE_BYTES: u64 = 2 * 1024 * 1024;

/// How many leading bytes are inspected for a NUL byte (D44).
pub const PROBE_BYTES: usize = 8 * 1024;

/// What kind of content a path holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileProbe {
    /// A regular file within the size cap with no NUL in its head.
    Text,
    /// A regular file containing a NUL byte in its first [`PROBE_BYTES`].
    Binary,
    /// A regular file larger than [`MAX_FILE_BYTES`].
    TooLarge,
}

/// Why a probe failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileError {
    /// The path is not a regular file.
    NotAFile,
    /// The file could not be read.
    Unreadable {
        /// A short, sanitised explanation.
        message: String,
    },
}

impl fmt::Display for FileError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAFile => formatter.write_str("this path is not a file"),
            Self::Unreadable { .. } => {
                formatter.write_str("this file could not be read; check its permissions")
            }
        }
    }
}

impl std::error::Error for FileError {}

/// Classifies paths before they reach the overlay.
pub trait Files: Send + Sync {
    /// Classifies `path` without reading more than [`PROBE_BYTES`].
    fn probe(&self, path: &Path) -> Result<FileProbe, FileError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_name_the_size_cap_in_bytes() {
        assert_eq!(MAX_FILE_BYTES, 2_097_152);
    }

    #[test]
    fn should_name_the_binary_probe_window() {
        assert_eq!(PROBE_BYTES, 8_192);
    }

    #[test]
    fn should_explain_the_next_action_when_the_path_is_not_a_file() {
        assert!(FileError::NotAFile.to_string().contains("not a file"));
    }
}
