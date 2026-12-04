//! `std::fs` probe for the diff overlay (R19, R21, D44).
//!
//! `metadata` rejects a directory and a file above 2 MiB before any content is
//! read. The first eight kibibytes are then scanned for a NUL byte: that is the
//! same heuristic git uses, and it prevents a binary from being rendered as
//! mojibake.

use std::fs::OpenOptions;
use std::io::Read;
#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

use robin_core::files::{FileError, FileProbe, Files, MAX_FILE_BYTES, PROBE_BYTES};
use robin_core::sanitize::external_text;

/// Classifies files through `std::fs`.
#[derive(Debug, Clone, Copy, Default)]
pub struct FsFiles;

impl Files for FsFiles {
    fn probe(&self, path: &Path) -> Result<FileProbe, FileError> {
        let mut options = OpenOptions::new();
        options.read(true);
        // A FIFO swapped in after a `metadata` check would block the open
        // forever. `O_NONBLOCK` makes that open return immediately, and the
        // handle is `fstat`ed below so the type cannot change after the check.
        #[cfg(unix)]
        options.custom_flags(libc::O_NONBLOCK);

        let mut file = options.open(path).map_err(|error| FileError::Unreadable {
            message: external_text(&error.to_string()),
        })?;

        let metadata = file.metadata().map_err(|error| FileError::Unreadable {
            message: external_text(&error.to_string()),
        })?;

        if !metadata.is_file() {
            return Err(FileError::NotAFile);
        }

        if metadata.len() > MAX_FILE_BYTES {
            return Ok(FileProbe::TooLarge);
        }

        let mut buffer = [0_u8; PROBE_BYTES];
        let read = file
            .read(&mut buffer)
            .map_err(|error| FileError::Unreadable {
                message: external_text(&error.to_string()),
            })?;

        if buffer[..read].contains(&0) {
            Ok(FileProbe::Binary)
        } else {
            Ok(FileProbe::Text)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn should_classify_a_text_file() {
        // Arrange
        let directory = tempfile::tempdir().expect("a temporary directory");
        let path = directory.path().join("notes.txt");
        fs::write(&path, "hello\nworld\n").expect("the file is writable");

        // Act
        let probe = FsFiles.probe(&path).expect("the file is readable");

        // Assert
        assert_eq!(probe, FileProbe::Text);
    }

    #[test]
    fn should_classify_a_binary_file_when_the_head_has_a_nul() {
        // Arrange
        let directory = tempfile::tempdir().expect("a temporary directory");
        let path = directory.path().join("image.png");
        fs::write(&path, [0x89_u8, 0x50, 0x4e, 0x47, 0, 0, 1, 2]).expect("the file is writable");

        // Act
        let probe = FsFiles.probe(&path).expect("the file is readable");

        // Assert
        assert_eq!(probe, FileProbe::Binary);
    }

    #[test]
    fn should_classify_a_file_above_the_cap_as_too_large() {
        // Arrange
        let directory = tempfile::tempdir().expect("a temporary directory");
        let path = directory.path().join("big.txt");
        let file = fs::File::create(&path).expect("the file is creatable");
        file.set_len(MAX_FILE_BYTES + 1).expect("the file grows");

        // Act
        let probe = FsFiles.probe(&path).expect("the file is readable");

        // Assert
        assert_eq!(probe, FileProbe::TooLarge);
    }

    #[test]
    fn should_reject_a_directory() {
        // Arrange
        let directory = tempfile::tempdir().expect("a temporary directory");

        // Act
        let result = FsFiles.probe(directory.path());

        // Assert
        assert_eq!(result, Err(FileError::NotAFile));
    }

    #[test]
    fn should_reject_a_fifo_without_blocking() {
        // Arrange
        let directory = tempfile::tempdir().expect("a temporary directory");
        let path = directory.path().join("pipe");
        let status = std::process::Command::new("mkfifo")
            .arg(&path)
            .status()
            .expect("mkfifo runs");
        assert!(status.success());

        // Act
        let start = std::time::Instant::now();
        let result = FsFiles.probe(&path);

        // Assert
        assert_eq!(result, Err(FileError::NotAFile));
        assert!(start.elapsed() < std::time::Duration::from_secs(1));
    }

    #[test]
    fn should_report_an_unreadable_path() {
        // Arrange
        let directory = tempfile::tempdir().expect("a temporary directory");

        // Act
        let result = FsFiles.probe(&directory.path().join("missing.txt"));

        // Assert
        assert!(matches!(result, Err(FileError::Unreadable { .. })));
    }
}
