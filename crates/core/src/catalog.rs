//! Listing the files a pane shows.
//!
//! Two lists exist: `[1]` is the repository tree (`.gitignore` respected, per
//! D37) and `[2]` is every file under the watched root (R2, no extension
//! filter). The adapter walks the filesystem; this module only names the
//! contract and the errors.

use std::fmt;
use std::path::{Path, PathBuf};

use crate::sanitize::single_line;

/// The largest listing Robin will hold in memory.
///
/// A watched root can be any absolute path (D38), including `/` or a home
/// directory. Fifty thousand entries is far beyond a normal repository and
/// keeps a pathological root from exhausting memory or blocking the worker.
pub const MAX_CATALOG_ENTRIES: usize = 50_000;

/// Why a listing failed, with a cause and a next action (R22).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CatalogError {
    /// The root does not exist or is not a directory.
    NotFound,
    /// A directory could not be read.
    Unreadable {
        /// The directory, sanitised for display.
        path: String,
        /// The operating system's message, sanitised for display.
        message: String,
    },
    /// The listing exceeded [`MAX_CATALOG_ENTRIES`].
    TooManyEntries {
        /// The cap that was exceeded.
        limit: usize,
    },
}

impl fmt::Display for CatalogError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound => {
                formatter.write_str("the folder does not exist; choose an existing folder")
            }
            Self::Unreadable { path, .. } => write!(
                formatter,
                "`{path}` could not be read; check its permissions or watch another folder"
            ),
            Self::TooManyEntries { limit } => write!(
                formatter,
                "this folder has more than {limit} files; watch a smaller folder"
            ),
        }
    }
}

impl std::error::Error for CatalogError {}

/// Lists files under a root.
pub trait FileCatalog: Send + Sync {
    /// Lists every file below `root`, skipping `.git`, without following
    /// symbolic links (D24).
    fn list_all(&self, root: &Path) -> Result<Vec<PathBuf>, CatalogError>;

    /// Lists the repository files below `root`, honouring `.gitignore` (D37).
    ///
    /// The same walk is used outside a repository; there is no ignore file to
    /// consult there (D38).
    fn list_tree(&self, root: &Path) -> Result<Vec<PathBuf>, CatalogError>;
}

/// One row of a flat listing: a path and its depth below the root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeRow {
    path: PathBuf,
    depth: usize,
}

impl TreeRow {
    /// Builds a row.
    pub fn new(path: impl Into<PathBuf>, depth: usize) -> Self {
        Self {
            path: path.into(),
            depth,
        }
    }

    /// Returns the path.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Returns how deep the path is below the root.
    pub fn depth(&self) -> usize {
        self.depth
    }
}

/// Orders paths so a directory precedes its children and siblings sort by name.
pub fn sort_paths(paths: &mut [PathBuf]) {
    paths.sort();
}

/// Returns a display label for a path, sanitised for the terminal (R20).
pub fn label(path: &Path) -> String {
    single_line(&path.to_string_lossy())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_keep_the_path_and_depth_when_building_a_row() {
        // Act
        let row = TreeRow::new("/repo/src/main.rs", 2);

        // Assert
        assert_eq!(row.path(), Path::new("/repo/src/main.rs"));
        assert_eq!(row.depth(), 2);
    }

    #[test]
    fn should_strip_an_escape_sequence_when_building_a_label() {
        // Act
        let label = label(Path::new("/repo/\u{1b}]0;pwned\u{7}.rs"));

        // Assert
        assert_eq!(label, "/repo/]0;pwned.rs");
    }

    #[test]
    fn should_explain_the_next_action_when_the_root_is_missing() {
        assert!(CatalogError::NotFound.to_string().contains("existing"));
    }

    #[test]
    fn should_explain_the_next_action_when_the_listing_is_too_large() {
        let message = CatalogError::TooManyEntries { limit: 3 }.to_string();

        assert!(message.contains("smaller folder"));
    }
}
