//! The plain-text log at `$XDG_STATE_HOME/robin/robin.log` (D49).
//!
//! Logging is opt-in above `warn` through `ROBIN_LOG` (`error`, `warn`, `info`,
//! `debug`, `trace`). The file rotates at 1 MiB and keeps three files in total.
//! Callers log names and states; translated text and file contents never reach
//! this module (AC-15).

use std::env;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use robin_core::sanitize::external_text;

/// The size at which the log rotates.
pub const MAX_BYTES: u64 = 1024 * 1024;

/// How many files the log keeps, including the current one.
pub const KEEP: usize = 3;

/// A log level, ordered so a configured level admits everything at or below it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    /// An error that affects the user's session.
    Error,
    /// A degraded capability.
    Warn,
    /// A lifecycle event.
    Info,
    /// Detail useful while debugging.
    Debug,
    /// Verbose detail.
    Trace,
}

impl Level {
    /// Parses a `ROBIN_LOG` value, case-insensitively.
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "error" => Some(Self::Error),
            "warn" | "warning" => Some(Self::Warn),
            "info" => Some(Self::Info),
            "debug" => Some(Self::Debug),
            "trace" => Some(Self::Trace),
            _ => None,
        }
    }

    /// Returns the label written into the file.
    pub fn label(self) -> &'static str {
        match self {
            Self::Error => "ERROR",
            Self::Warn => "WARN",
            Self::Info => "INFO",
            Self::Debug => "DEBUG",
            Self::Trace => "TRACE",
        }
    }
}

/// Appends timestamped lines to one rotating file.
#[derive(Debug, Clone)]
pub struct Logger {
    path: Option<PathBuf>,
    level: Level,
}

impl Logger {
    /// Builds a logger from `ROBIN_LOG`, defaulting to `warn`.
    ///
    /// Returns a disabled logger when no state directory can be determined.
    pub fn from_env() -> Self {
        let level = env::var("ROBIN_LOG")
            .ok()
            .and_then(|value| Level::parse(&value))
            .unwrap_or(Level::Warn);

        Self {
            path: state_dir().map(|directory| directory.join("robin.log")),
            level,
        }
    }

    /// Builds a logger that writes nowhere.
    #[cfg(test)]
    pub fn disabled() -> Self {
        Self {
            path: None,
            level: Level::Warn,
        }
    }

    /// Builds a logger at an explicit path, for tests and embedding.
    #[cfg(test)]
    pub fn at(path: impl Into<PathBuf>, level: Level) -> Self {
        Self {
            path: Some(path.into()),
            level,
        }
    }

    /// Returns the level this logger admits.
    #[cfg(test)]
    pub fn level(&self) -> Level {
        self.level
    }

    /// Records an error.
    pub fn error(&self, message: &str) {
        self.log(Level::Error, message);
    }

    /// Records a warning.
    pub fn warn(&self, message: &str) {
        self.log(Level::Warn, message);
    }

    /// Records a lifecycle event.
    pub fn info(&self, message: &str) {
        self.log(Level::Info, message);
    }

    /// Records a debugging detail.
    pub fn debug(&self, message: &str) {
        self.log(Level::Debug, message);
    }

    /// Records one line when the level is admitted.
    pub fn log(&self, level: Level, message: &str) {
        if level > self.level {
            return;
        }

        let Some(path) = &self.path else {
            return;
        };

        // One line per event: a newline or a control character inside a message
        // would forge entries or inject a terminal sequence into the log.
        let message = external_text(message).replace(['\n', '\r', '\t'], " ");
        let line = format!("{} {} {}\n", epoch_seconds(), level.label(), message);

        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }

        if fs::metadata(path).is_ok_and(|metadata| metadata.len() >= MAX_BYTES) {
            rotate(path);
        }

        let mut options = OpenOptions::new();
        options.create(true).append(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }

        let Ok(mut file) = options.open(path) else {
            return;
        };
        let _ = file.write_all(line.as_bytes());
    }
}

/// Rotates `path` by one slot, dropping the oldest file.
fn rotate(path: &Path) {
    let oldest = numbered(path, KEEP - 1);
    let _ = fs::remove_file(&oldest);

    for index in (1..KEEP - 1).rev() {
        let from = numbered(path, index);
        let to = numbered(path, index + 1);
        let _ = fs::rename(from, to);
    }

    let _ = fs::rename(path, numbered(path, 1));
}

fn numbered(path: &Path, index: usize) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(format!(".{index}"));
    PathBuf::from(name)
}

fn epoch_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or(0)
}

fn state_dir() -> Option<PathBuf> {
    let base = env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            env::var_os("HOME").map(|home| Path::new(&home).join(".local").join("state"))
        })?;

    Some(base.join("robin"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch() -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|elapsed| elapsed.as_nanos())
            .unwrap_or(0);
        let directory = env::temp_dir().join(format!("robin-log-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&directory).expect("the scratch directory is created");
        directory
    }

    #[test]
    fn should_parse_every_supported_level_case_insensitively() {
        // Act
        let levels = [
            Level::parse("ERROR"),
            Level::parse("warn"),
            Level::parse("Info"),
            Level::parse("debug"),
            Level::parse("TRACE"),
        ];

        // Assert
        assert_eq!(
            levels,
            [
                Some(Level::Error),
                Some(Level::Warn),
                Some(Level::Info),
                Some(Level::Debug),
                Some(Level::Trace),
            ]
        );
        assert_eq!(Level::parse("chatty"), None);
    }

    #[test]
    fn should_drop_a_line_above_the_configured_level() {
        // Arrange
        let directory = scratch();
        let path = directory.join("robin.log");
        let logger = Logger::at(&path, Level::Warn);

        // Act
        logger.info("hidden");
        logger.warn("kept");

        // Assert
        let contents = fs::read_to_string(&path).expect("the log exists");
        assert!(!contents.contains("hidden"));
        assert!(contents.contains("WARN kept"));
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn should_keep_one_line_per_event_when_the_message_has_newlines() {
        // Arrange
        let directory = scratch();
        let path = directory.join("robin.log");
        let logger = Logger::at(&path, Level::Info);

        // Act
        logger.info("first\nsecond");

        // Assert
        let contents = fs::read_to_string(&path).expect("the log exists");
        assert_eq!(contents.lines().count(), 1);
        assert!(contents.contains("first second"));
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn should_rotate_at_the_size_limit_and_keep_three_files() {
        // Arrange
        let directory = scratch();
        let path = directory.join("robin.log");
        fs::write(&path, vec![b'x'; MAX_BYTES as usize]).expect("the oversized log is written");
        let logger = Logger::at(&path, Level::Warn);

        // Act
        logger.warn("after rotation");

        // Assert
        assert!(path.is_file());
        assert!(numbered(&path, 1).is_file());
        assert!(!numbered(&path, 2).exists());
        assert!(
            fs::read_to_string(&path)
                .expect("the fresh log exists")
                .contains("after rotation")
        );
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn should_discard_the_oldest_file_when_rotating_at_the_limit() {
        // Arrange
        let directory = scratch();
        let path = directory.join("robin.log");
        fs::write(&path, vec![b'x'; MAX_BYTES as usize]).expect("the oversized log is written");
        fs::write(numbered(&path, 1), "older").expect("the first rotation exists");
        fs::write(numbered(&path, 2), "oldest").expect("the second rotation exists");
        let logger = Logger::at(&path, Level::Warn);

        // Act
        logger.warn("after rotation");

        // Assert
        assert_eq!(
            fs::read_to_string(numbered(&path, 2)).expect("the second rotation exists"),
            "older"
        );
        assert!(!numbered(&path, 3).exists());
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn should_write_nothing_when_disabled() {
        // Arrange
        let logger = Logger::disabled();

        // Act: no panic and no path is touched.
        logger.error("nowhere");

        // Assert
        assert_eq!(logger.level(), Level::Warn);
    }
}
