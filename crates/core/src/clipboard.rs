//! The OS clipboard, used by `[V] Paste here` and `[C] Copy all` (R10, D26).
//!
//! Clipboard text is external: it is sanitised before it reaches the input
//! buffer, and the adapter never logs it (R17).

use std::fmt;

use crate::sanitize::external_text;

/// Why the clipboard could not be used (R22).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClipboardError {
    /// No clipboard backend is reachable.
    Unavailable {
        /// A short, sanitised explanation.
        message: String,
    },
}

impl ClipboardError {
    /// Builds an error from a backend message, sanitising it for display.
    pub fn unavailable(message: impl AsRef<str>) -> Self {
        Self::Unavailable {
            message: external_text(message.as_ref()),
        }
    }
}

impl fmt::Display for ClipboardError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unavailable { .. } => formatter.write_str(
                "the clipboard is unavailable; install `wl-clipboard` on Wayland or `xclip` on X11",
            ),
        }
    }
}

impl std::error::Error for ClipboardError {}

/// Reads and writes plain text through the operating system clipboard.
///
/// The clipboard is used from the UI thread only, so the port does not require
/// `Send + Sync`: `arboard`'s Linux handle is not thread-safe.
pub trait Clipboard {
    /// Returns the current clipboard text, sanitised.
    fn read(&self) -> Result<String, ClipboardError>;

    /// Replaces the clipboard text.
    fn write(&self, text: &str) -> Result<(), ClipboardError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_name_the_backend_when_the_clipboard_is_unavailable() {
        // Act
        let message = ClipboardError::unavailable("no display").to_string();

        // Assert
        assert!(message.contains("wl-clipboard"));
        assert!(message.contains("xclip"));
    }

    #[test]
    fn should_strip_control_characters_from_the_backend_message() {
        // Act
        let error = ClipboardError::unavailable("bad\u{1b}]0;pwned");

        // Assert
        assert_eq!(
            error,
            ClipboardError::Unavailable {
                message: "bad]0;pwned".to_owned()
            }
        );
    }
}
