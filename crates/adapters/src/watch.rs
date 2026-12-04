//! `notify`-backed filesystem watcher for the `[2]` pane (D24).
//!
//! One recursive watch is installed on the chosen root and handed to
//! `notify-debouncer-full`, which collapses the burst of kernel events produced
//! by a single save into one event after 200 ms. The port reports only created,
//! modified, and removed (R3); every other kind is mapped to the closest one.
//!
//! The `.git` directory is filtered here (D24). Everything else is reported,
//! including build output: R2 asks for *all* files, so the pane, not the
//! watcher, decides what is useful. `.gitignore` filtering belongs to the tree
//! pane (D37, D38) and is deliberately not applied to `[2]`.

use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::time::Duration;

use notify::event::{ModifyKind, RenameMode};
use notify::{EventKind, RecommendedWatcher, RecursiveMode};
use notify_debouncer_full::{
    DebounceEventResult, DebouncedEvent, Debouncer, RecommendedCache, new_debouncer,
};
use robin_core::sanitize::external_text;
use robin_core::watch::{WatchError, WatchEvent, WatchEventKind, WatchHandle, Watcher};

/// The debounce window required by D24.
const DEBOUNCE: Duration = Duration::from_millis(200);

/// Watches one folder recursively through `notify`.
#[derive(Debug, Clone)]
pub struct NotifyWatcher {
    debounce: Duration,
}

impl Default for NotifyWatcher {
    fn default() -> Self {
        Self::new()
    }
}

impl NotifyWatcher {
    /// Creates a watcher with the 200 ms debounce from D24.
    pub fn new() -> Self {
        Self { debounce: DEBOUNCE }
    }

    /// Creates a watcher with an explicit debounce, for tests.
    #[cfg(test)]
    fn with_debounce(debounce: Duration) -> Self {
        Self { debounce }
    }
}

impl Watcher for NotifyWatcher {
    fn watch(
        &self,
        root: &Path,
        sink: Sender<WatchEvent>,
    ) -> Result<Box<dyn WatchHandle>, WatchError> {
        if !root.is_dir() {
            return Err(WatchError::NotFound);
        }

        let handler = move |result: DebounceEventResult| {
            let Ok(events) = result else {
                return;
            };

            for event in events {
                emit(&event, &sink);
            }
        };

        let mut debouncer = new_debouncer(self.debounce, None, handler).map_err(map_error)?;
        debouncer
            .watch(root, RecursiveMode::Recursive)
            .map_err(map_error)?;

        Ok(Box::new(NotifyHandle {
            debouncer: Some(debouncer),
        }))
    }
}

/// The live debouncer. Dropping it stops the thread and releases the watch.
struct NotifyHandle {
    debouncer: Option<Debouncer<RecommendedWatcher, RecommendedCache>>,
}

impl WatchHandle for NotifyHandle {
    fn stop(mut self: Box<Self>) {
        // Taking and dropping the debouncer runs its `Drop`, which signals the
        // worker and joins it.
        self.debouncer.take();
    }
}

/// Sends one `notify` event to the port, splitting renames and ignoring
/// `.git`.
fn emit(event: &DebouncedEvent, sink: &Sender<WatchEvent>) {
    match event.kind {
        EventKind::Access(_) => {}
        EventKind::Create(_) => send_all(event, sink, WatchEventKind::Created),
        EventKind::Remove(_) => send_all(event, sink, WatchEventKind::Removed),
        EventKind::Modify(ModifyKind::Name(rename)) => match rename {
            RenameMode::From => send_all(event, sink, WatchEventKind::Removed),
            RenameMode::To => send_all(event, sink, WatchEventKind::Created),
            RenameMode::Both | RenameMode::Any | RenameMode::Other => {
                // `Both` carries the old path first and the new one last.
                if event.paths.len() >= 2 {
                    send(sink, WatchEventKind::Removed, &event.paths[0]);
                    send(
                        sink,
                        WatchEventKind::Created,
                        &event.paths[event.paths.len() - 1],
                    );
                } else {
                    send_all(event, sink, WatchEventKind::Modified);
                }
            }
        },
        EventKind::Modify(_) => send_all(event, sink, WatchEventKind::Modified),
        // `Any` is the catch-all the backend uses when it cannot classify the
        // change. Treat it as a modification; the catalogue re-reads the path.
        EventKind::Any | EventKind::Other => {
            send_all(event, sink, WatchEventKind::Modified);
        }
    }
}

fn send_all(event: &DebouncedEvent, sink: &Sender<WatchEvent>, kind: WatchEventKind) {
    for path in &event.paths {
        send(sink, kind, path);
    }
}

fn send(sink: &Sender<WatchEvent>, kind: WatchEventKind, path: &PathBuf) {
    if is_ignored(path) {
        return;
    }

    // A path can be relevant even when the event was for a directory; the
    // catalogue decides whether it is a file. Removing a file means the path no
    // longer exists, so it cannot be filtered by metadata here.
    let _ = sink.send(WatchEvent::new(kind, path));
}

/// Returns `true` for paths inside a `.git` directory at any depth.
fn is_ignored(path: &Path) -> bool {
    path.components()
        .any(|component| component.as_os_str() == ".git")
}

fn map_error(error: notify::Error) -> WatchError {
    let message = external_text(&error.to_string());

    match error.kind {
        notify::ErrorKind::PathNotFound => WatchError::NotFound,
        notify::ErrorKind::MaxFilesWatch => WatchError::LimitReached { message },
        _ => WatchError::Unavailable { message },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::mpsc::{self, Receiver};
    use std::thread;
    use std::time::Instant;

    fn watch(directory: &Path) -> (Box<dyn WatchHandle>, Receiver<WatchEvent>) {
        let (sender, receiver) = mpsc::channel();
        let handle = NotifyWatcher::with_debounce(Duration::from_millis(50))
            .watch(directory, sender)
            .expect("the temporary directory can be watched");

        (handle, receiver)
    }

    fn receive(receiver: &Receiver<WatchEvent>) -> Option<WatchEvent> {
        receiver.recv_timeout(Duration::from_secs(3)).ok()
    }

    #[test]
    fn should_report_a_file_when_it_is_created() {
        // Arrange
        let directory = tempfile::tempdir().expect("a temporary directory");
        let (handle, events) = watch(directory.path());
        let path = directory.path().join("notes.txt");

        // Act
        fs::write(&path, "hello").expect("the file is writable");
        let event = receive(&events);

        // Assert
        handle.stop();
        let event = event.expect("the creation is reported");
        assert_eq!(event.kind(), WatchEventKind::Created);
        assert_eq!(event.path(), path);
    }

    #[test]
    fn should_report_a_file_when_it_is_modified() {
        // Arrange
        let directory = tempfile::tempdir().expect("a temporary directory");
        let path = directory.path().join("notes.txt");
        fs::write(&path, "before").expect("the file is writable");
        let (handle, events) = watch(directory.path());
        let deadline = Instant::now() + Duration::from_secs(2);

        // Act
        fs::write(&path, "after").expect("the file is writable");
        let event = loop {
            match receive(&events) {
                Some(event) if event.path() == path && event.kind() == WatchEventKind::Modified => {
                    break event;
                }
                Some(_) if Instant::now() < deadline => continue,
                other => break other.expect("the modification is reported"),
            }
        };

        // Assert
        handle.stop();
        assert_eq!(event.kind(), WatchEventKind::Modified);
        assert_eq!(event.path(), path);
    }

    #[test]
    fn should_report_a_file_when_it_is_removed() {
        // Arrange
        let directory = tempfile::tempdir().expect("a temporary directory");
        let path = directory.path().join("notes.txt");
        fs::write(&path, "hello").expect("the file is writable");
        let (handle, events) = watch(directory.path());
        let deadline = Instant::now() + Duration::from_secs(2);

        // Act
        fs::remove_file(&path).expect("the file is removable");
        let event = loop {
            match receive(&events) {
                Some(event) if event.path() == path && event.kind() == WatchEventKind::Removed => {
                    break event;
                }
                Some(_) if Instant::now() < deadline => continue,
                other => break other.expect("the removal is reported"),
            }
        };

        // Assert
        handle.stop();
        assert_eq!(event.kind(), WatchEventKind::Removed);
        assert_eq!(event.path(), path);
    }

    #[test]
    fn should_not_report_anything_when_only_git_changes() {
        // Arrange
        let directory = tempfile::tempdir().expect("a temporary directory");
        let git = directory.path().join(".git");
        fs::create_dir(&git).expect("the directory is creatable");
        let (handle, events) = watch(directory.path());

        // Act
        fs::write(git.join("index"), "binary").expect("the file is writable");

        // Assert
        let event = events.recv_timeout(Duration::from_secs(1)).ok();
        handle.stop();
        assert!(
            event.is_none(),
            "a .git change must not reach the pane, got {event:?}"
        );
    }

    #[test]
    fn should_reject_a_directory_that_does_not_exist() {
        // Arrange
        let directory = tempfile::tempdir().expect("a temporary directory");
        let (sender, _receiver) = mpsc::channel();

        // Act
        let result = NotifyWatcher::new().watch(&directory.path().join("missing"), sender);

        // Assert
        assert_eq!(result.err(), Some(WatchError::NotFound));
    }

    #[test]
    fn should_ignore_a_path_below_a_git_directory_at_any_depth() {
        assert!(is_ignored(Path::new("/repo/.git/objects/ab")));
        assert!(is_ignored(Path::new("/repo/sub/.git/config")));
        assert!(!is_ignored(Path::new("/repo/.github/workflow.yml")));
        assert!(!is_ignored(Path::new("/repo/src/main.rs")));
    }

    #[test]
    fn should_stop_the_thread_without_panicking() {
        // Arrange
        let directory = tempfile::tempdir().expect("a temporary directory");
        let (handle, _events) = watch(directory.path());

        // Act
        handle.stop();

        // Assert: the drop completed and the directory can be removed, which
        // would fail on some platforms if a watch were still open.
        thread::sleep(Duration::from_millis(10));
        drop(directory);
    }
}
