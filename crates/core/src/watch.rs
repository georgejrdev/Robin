//! Filesystem watching for the `[2]` pane.
//!
//! The port reports only the three changes R3 names: created, modified, and
//! removed. De-duplication is the adapter's job (a 200 ms debounce, D18); the
//! domain keeps the event vocabulary small so the UI model stays simple.

use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

/// What happened to a watched path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WatchEventKind {
    /// The path appeared.
    Created,
    /// The path changed.
    Modified,
    /// The path disappeared.
    Removed,
}

/// One change under the watched root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchEvent {
    kind: WatchEventKind,
    path: PathBuf,
}

impl WatchEvent {
    /// Builds an event.
    pub fn new(kind: WatchEventKind, path: impl Into<PathBuf>) -> Self {
        Self {
            kind,
            path: path.into(),
        }
    }

    /// Returns what happened.
    pub fn kind(&self) -> WatchEventKind {
        self.kind
    }

    /// Returns the affected path.
    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// Why a watch could not be established.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WatchError {
    /// The root does not exist or is not a directory.
    NotFound,
    /// The operating system's watch limit is exhausted.
    LimitReached {
        /// A short, sanitised explanation.
        message: String,
    },
    /// Any other failure reported by the platform watcher.
    Unavailable {
        /// A short, sanitised explanation.
        message: String,
    },
}

impl fmt::Display for WatchError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound => {
                formatter.write_str("the watched folder does not exist; choose an existing folder")
            }
            Self::LimitReached { .. } => formatter.write_str(
                "the system watch limit was reached; raise the inotify limit or watch a smaller folder",
            ),
            Self::Unavailable { .. } => {
                formatter.write_str("the filesystem watcher could not start for this folder")
            }
        }
    }
}

impl std::error::Error for WatchError {}

/// Stops a running watch when dropped or stopped explicitly.
pub trait WatchHandle: Send {
    /// Stops the watch and releases its platform resources.
    fn stop(self: Box<Self>);
}

/// Establishes recursive watches over a folder.
pub trait Watcher: Send + Sync {
    /// Watches `root` recursively and sends every debounced change to `sink`.
    ///
    /// # Errors
    ///
    /// Returns [`WatchError`] when the folder is missing or the platform
    /// watcher cannot be established.
    fn watch(
        &self,
        root: &Path,
        sink: Sender<WatchEvent>,
    ) -> Result<Box<dyn WatchHandle>, WatchError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_keep_the_kind_and_path_when_building_an_event() {
        // Act
        let event = WatchEvent::new(WatchEventKind::Created, "/tmp/project/main.rs");

        // Assert
        assert_eq!(event.kind(), WatchEventKind::Created);
        assert_eq!(event.path(), Path::new("/tmp/project/main.rs"));
    }

    #[test]
    fn should_explain_the_next_action_when_the_folder_is_missing() {
        // Act
        let message = WatchError::NotFound.to_string();

        // Assert
        assert!(message.contains("does not exist"));
    }

    #[test]
    fn should_explain_the_inotify_limit_when_it_is_reached() {
        // Act
        let message = WatchError::LimitReached {
            message: "too many watches".to_owned(),
        }
        .to_string();

        // Assert
        assert!(message.contains("inotify"));
    }
}
