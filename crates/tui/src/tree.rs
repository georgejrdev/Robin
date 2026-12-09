//! The `[1]` file tree: a flat list of rows derived from a set of files.
//!
//! Building the hierarchy once and flattening it on every toggle keeps the
//! renderer free of filesystem calls. Directories are derived from the files
//! themselves, so an empty directory is invisible — the pane shows what the
//! catalogue returned.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};

/// One rendered row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// The absolute path.
    pub path: PathBuf,
    /// How deep the row sits below the root.
    pub depth: usize,
    /// Whether the row is a directory.
    pub is_dir: bool,
}

/// The tree hierarchy and the cursor.
#[derive(Debug, Default)]
pub struct TreeState {
    children: BTreeMap<PathBuf, BTreeSet<PathBuf>>,
    directories: HashSet<PathBuf>,
    collapsed: HashSet<PathBuf>,
    rows: Vec<Row>,
    selected: usize,
    offset: usize,
}

impl TreeState {
    /// Builds a tree from the files below `root`.
    pub fn new(root: &Path, files: &[PathBuf]) -> Self {
        let mut state = Self::default();
        state.reload(root, files);
        state
    }

    /// Re-derives the hierarchy from `files`, preserving the user's place.
    ///
    /// Collapsed directories, the selected path (or the nearest surviving row
    /// when it disappeared), and the scroll offset survive the refresh (D78).
    pub fn reload(&mut self, root: &Path, files: &[PathBuf]) {
        let previous_selected = self.selected_path().map(Path::to_path_buf);
        let previous_index = self.selected;
        let previous_offset = self.offset;

        let (children, directories) = hierarchy(root, files);
        self.children = children;
        self.directories = directories;

        self.rebuild(root);
        self.selected = previous_selected
            .and_then(|path| self.rows.iter().position(|row| row.path == path))
            .unwrap_or_else(|| previous_index.min(self.rows.len().saturating_sub(1)));
        self.offset = previous_offset.min(self.rows.len().saturating_sub(1));
    }

    /// Returns the visible rows.
    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// Returns the selected row.
    pub fn selected_row(&self) -> Option<&Row> {
        self.rows.get(self.selected)
    }

    /// Returns the selected row's path.
    pub fn selected_path(&self) -> Option<&Path> {
        self.rows.get(self.selected).map(|row| row.path.as_path())
    }

    /// Returns whether the selected row is a directory.
    pub fn selected_is_dir(&self) -> bool {
        self.rows.get(self.selected).is_some_and(|row| row.is_dir)
    }

    /// Returns whether the selected row is a collapsed directory.
    pub fn is_collapsed(&self) -> bool {
        self.selected_path()
            .is_some_and(|path| self.is_path_collapsed(path))
    }

    /// Returns whether `path` is a collapsed directory.
    pub fn is_path_collapsed(&self, path: &Path) -> bool {
        self.collapsed.contains(path)
    }

    /// Returns the cursor's row index.
    pub fn selected(&self) -> usize {
        self.selected
    }

    /// Returns the first visible row.
    pub fn offset(&self) -> usize {
        self.offset
    }

    /// Moves the cursor by `delta`, clamped to the visible rows.
    pub fn move_cursor(&mut self, delta: isize) {
        if self.rows.is_empty() {
            return;
        }

        let last = self.rows.len() - 1;
        self.selected = if delta.is_negative() {
            self.selected.saturating_sub(delta.unsigned_abs())
        } else {
            (self.selected + delta as usize).min(last)
        };
    }

    /// Moves the cursor to the first or last row.
    pub fn move_to(&mut self, end: bool) {
        if !self.rows.is_empty() {
            self.selected = if end { self.rows.len() - 1 } else { 0 };
        }
    }

    /// Keeps the cursor inside a viewport of `height` rows.
    pub fn ensure_visible(&mut self, height: usize) {
        if height == 0 || self.rows.is_empty() {
            self.offset = 0;
            return;
        }

        if self.selected < self.offset {
            self.offset = self.selected;
        } else if self.selected >= self.offset + height {
            self.offset = self.selected + 1 - height;
        }

        let max = self.rows.len().saturating_sub(height);
        self.offset = self.offset.min(max);
    }

    /// Toggles a directory and returns `true` when the row was a directory.
    pub fn toggle(&mut self, root: &Path) -> bool {
        let Some(row) = self.rows.get(self.selected).cloned() else {
            return false;
        };
        if !row.is_dir {
            return false;
        }

        if !self.collapsed.remove(&row.path) {
            self.collapsed.insert(row.path.clone());
        }

        self.rebuild(root);
        self.selected = self
            .rows
            .iter()
            .position(|candidate| candidate.path == row.path)
            .unwrap_or(0);
        true
    }

    /// Rebuilds the visible rows from the hierarchy.
    pub fn rebuild(&mut self, root: &Path) {
        self.rows.clear();
        self.visit(root, 0);

        if self.selected >= self.rows.len() {
            self.selected = self.rows.len().saturating_sub(1);
        }
        if self.offset >= self.rows.len() {
            self.offset = 0;
        }
    }

    fn visit(&mut self, directory: &Path, depth: usize) {
        let Some(children) = self.children.get(directory) else {
            return;
        };
        let children: Vec<PathBuf> = children.iter().cloned().collect();

        for child in &children {
            let is_dir = self.directories.contains(child);
            self.rows.push(Row {
                path: child.clone(),
                depth,
                is_dir,
            });

            if is_dir && !self.collapsed.contains(child) {
                self.visit(child, depth + 1);
            }
        }
    }
}

/// Builds the parent → children map and the directory set from `files`.
fn hierarchy(
    root: &Path,
    files: &[PathBuf],
) -> (BTreeMap<PathBuf, BTreeSet<PathBuf>>, HashSet<PathBuf>) {
    let mut children: BTreeMap<PathBuf, BTreeSet<PathBuf>> = BTreeMap::new();
    let mut directories = HashSet::new();

    for file in files {
        let Some(relative) = file.strip_prefix(root).ok() else {
            continue;
        };

        let mut parent = root.to_path_buf();
        for component in relative.components() {
            let child = parent.join(component);
            children
                .entry(parent.clone())
                .or_default()
                .insert(child.clone());

            if child != *file {
                directories.insert(child.clone());
            }

            parent = child;
        }
    }

    (children, directories)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files() -> (PathBuf, Vec<PathBuf>) {
        let root = PathBuf::from("/repo");
        let files = vec![
            root.join("README.md"),
            root.join("src/lib.rs"),
            root.join("src/main.rs"),
            root.join("target/debug/build.log"),
        ];
        (root, files)
    }

    #[test]
    fn should_put_directories_before_their_children() {
        // Arrange
        let (root, files) = files();

        // Act
        let tree = TreeState::new(&root, &files);
        let paths: Vec<_> = tree
            .rows()
            .iter()
            .map(|row| row.path.to_string_lossy().into_owned())
            .collect();

        // Assert
        assert_eq!(
            paths,
            [
                "/repo/README.md",
                "/repo/src",
                "/repo/src/lib.rs",
                "/repo/src/main.rs",
                "/repo/target",
                "/repo/target/debug",
                "/repo/target/debug/build.log",
            ]
        );
    }

    #[test]
    fn should_hide_the_children_when_a_directory_is_collapsed() {
        // Arrange
        let (root, files) = files();
        let mut tree = TreeState::new(&root, &files);
        tree.move_to(false);
        tree.move_cursor(1);

        // Act
        assert!(tree.toggle(&root));

        // Assert
        let paths: Vec<_> = tree
            .rows()
            .iter()
            .map(|row| row.path.to_string_lossy().into_owned())
            .collect();
        assert!(paths.contains(&"/repo/src".to_owned()));
        assert!(!paths.contains(&"/repo/src/main.rs".to_owned()));
    }

    #[test]
    fn should_expand_the_children_again_when_toggled_twice() {
        // Arrange
        let (root, files) = files();
        let mut tree = TreeState::new(&root, &files);
        tree.move_cursor(1);

        // Act
        tree.toggle(&root);
        tree.toggle(&root);

        // Assert
        assert!(
            tree.rows()
                .iter()
                .any(|row| row.path.ends_with("src/main.rs"))
        );
    }

    #[test]
    fn should_keep_the_selection_inside_the_viewport() {
        // Arrange
        let (root, files) = files();
        let mut tree = TreeState::new(&root, &files);

        // Act
        tree.move_to(true);
        tree.ensure_visible(3);

        // Assert
        assert_eq!(tree.offset(), tree.rows().len() - 3);
    }

    #[test]
    fn should_report_the_selected_path_and_kind() {
        // Arrange
        let (root, files) = files();
        let tree = TreeState::new(&root, &files);

        // Act
        let path = tree.selected_path().map(Path::to_path_buf);
        let is_dir = tree.selected_is_dir();

        // Assert
        assert_eq!(path, Some(root.join("README.md")));
        assert!(!is_dir);
    }

    #[test]
    fn should_report_a_directory_as_collapsed_only_after_toggling_it() {
        // Arrange
        let (root, files) = files();
        let mut tree = TreeState::new(&root, &files);
        tree.move_cursor(1);

        // Act
        let before = tree.is_collapsed();
        tree.toggle(&root);

        // Assert
        assert!(!before);
        assert!(tree.selected_is_dir());
        assert!(tree.is_collapsed());
    }

    #[test]
    fn should_ignore_files_outside_the_root() {
        // Arrange
        let root = PathBuf::from("/repo");
        let files = vec![PathBuf::from("/elsewhere/main.rs")];

        // Act
        let tree = TreeState::new(&root, &files);

        // Assert
        assert!(tree.rows().is_empty());
    }

    #[test]
    fn should_keep_a_collapsed_directory_when_reloading() {
        // Arrange: collapse `src`.
        let (root, files) = files();
        let mut tree = TreeState::new(&root, &files);
        tree.move_cursor(1);
        tree.toggle(&root);

        // Act
        tree.reload(&root, &files);

        // Assert
        assert!(tree.is_path_collapsed(&root.join("src")));
        assert!(
            !tree
                .rows()
                .iter()
                .any(|row| row.path == root.join("src/main.rs"))
        );
    }

    #[test]
    fn should_keep_the_selected_path_when_a_file_is_inserted_above_it() {
        // Arrange: select `src/main.rs` (index 3).
        let (root, files) = files();
        let mut tree = TreeState::new(&root, &files);
        tree.move_cursor(3);
        let selected = tree.selected_path().map(Path::to_path_buf);
        assert_eq!(selected, Some(root.join("src/main.rs")));

        let mut updated = files.clone();
        updated.push(root.join("AAA.md"));

        // Act
        tree.reload(&root, &updated);

        // Assert
        assert_eq!(tree.selected_path().map(Path::to_path_buf), selected);
    }

    #[test]
    fn should_fall_back_to_the_nearest_row_when_the_selected_path_is_removed() {
        // Arrange: select the last row, then remove it.
        let (root, files) = files();
        let mut tree = TreeState::new(&root, &files);
        tree.move_to(true);
        let removed = root.join("target/debug/build.log");
        let updated: Vec<PathBuf> = files.into_iter().filter(|path| path != &removed).collect();

        // Act
        tree.reload(&root, &updated);

        // Assert: the selection clamps to the last surviving row, and the
        // directory that only existed because of the removed file is gone.
        assert_eq!(tree.selected(), tree.rows().len() - 1);
        assert_eq!(
            tree.selected_path().map(Path::to_path_buf),
            Some(root.join("src/main.rs"))
        );
    }

    #[test]
    fn should_clamp_the_offset_when_the_tree_shrinks() {
        // Arrange: scroll near the bottom, then shrink the tree to one row.
        let (root, files) = files();
        let mut tree = TreeState::new(&root, &files);
        tree.move_to(true);
        tree.ensure_visible(2);
        let updated = vec![root.join("README.md")];

        // Act
        tree.reload(&root, &updated);

        // Assert
        assert_eq!(tree.rows().len(), 1);
        assert_eq!(tree.offset(), 0);
    }
}
