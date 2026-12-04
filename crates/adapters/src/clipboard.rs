//! `arboard` clipboard adapter (D26).
//!
//! `arboard` is constructed lazily so a headless launch still succeeds: the
//! clipboard failure is reported when the user presses `[V]` or `[C]`, not at
//! startup (R22). On Wayland the `wayland-data-control` feature is enabled at
//! build time; on X11 the crate's default backend is used.

use std::fmt;
use std::sync::Mutex;

use robin_core::clipboard::{Clipboard, ClipboardError};
use robin_core::sanitize::external_text;

/// Reads and writes text through `arboard`.
#[derive(Default)]
pub struct ArboardClipboard {
    inner: Mutex<Option<arboard::Clipboard>>,
}

impl fmt::Debug for ArboardClipboard {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("ArboardClipboard")
    }
}

impl ArboardClipboard {
    /// Creates an adapter that connects to the clipboard on first use.
    pub fn new() -> Self {
        Self::default()
    }

    fn with<T>(
        &self,
        operation: impl FnOnce(&mut arboard::Clipboard) -> Result<T, arboard::Error>,
    ) -> Result<T, ClipboardError> {
        let mut guard = self.inner.lock().map_err(|_| {
            ClipboardError::unavailable("the clipboard lock was poisoned by an earlier failure")
        })?;

        if guard.is_none() {
            let clipboard = arboard::Clipboard::new()
                .map_err(|error| ClipboardError::unavailable(error.to_string()))?;
            *guard = Some(clipboard);
        }

        let clipboard = guard.as_mut().expect("the clipboard was just installed");
        operation(clipboard).map_err(|error| ClipboardError::unavailable(error.to_string()))
    }
}

impl Clipboard for ArboardClipboard {
    fn read(&self) -> Result<String, ClipboardError> {
        self.with(|clipboard| {
            let text = clipboard.get_text()?;
            Ok(external_text(&text))
        })
    }

    fn write(&self, text: &str) -> Result<(), ClipboardError> {
        self.with(|clipboard| clipboard.set_text(text.to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_prepare_a_clipboard_when_constructed() {
        // The adapter is lazy; constructing it must never touch the display
        // server, so it works in a headless test runner.
        let clipboard = ArboardClipboard::new();
        assert!(
            clipboard
                .inner
                .lock()
                .expect("the lock is usable")
                .is_none()
        );
    }
}
