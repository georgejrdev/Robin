//! Filesystem catalogue: the `[1]` tree and the `[2]` watched list.
//!
//! `[2]` uses a plain walk: every file below the root, `.git` excluded (D24),
//! no extension filter (R2). `[1]` uses the `ignore` crate so `.gitignore`,
//! `.git/info/exclude`, and the user's global ignore file apply (D37). Ignore
//! rules are consulted only inside a repository (`require_git`), matching D38.

use std::fs;
use std::path::{Path, PathBuf};

use ignore::WalkBuilder;
use robin_core::catalog::{CatalogError, FileCatalog, MAX_CATALOG_ENTRIES};
use robin_core::sanitize::external_text;

/// The deepest directory the plain walk descends into.
///
/// A symlink loop cannot recurse because symlinks are not followed, but a
/// pathological tree can still be deep. Sixty-four levels is far beyond any
/// real repository and keeps the stack bounded.
const MAX_DEPTH: usize = 64;

/// Lists files through `std::fs` and the `ignore` crate.
#[derive(Debug, Clone, Copy, Default)]
pub struct FsCatalog;

impl FileCatalog for FsCatalog {
    fn list_all(&self, root: &Path) -> Result<Vec<PathBuf>, CatalogError> {
        if !root.is_dir() {
            return Err(CatalogError::NotFound);
        }

        let mut files = Vec::new();
        walk(root, 0, &mut files)?;
        files.sort();
        Ok(files)
    }

    fn list_tree(&self, root: &Path) -> Result<Vec<PathBuf>, CatalogError> {
        if !root.is_dir() {
            return Err(CatalogError::NotFound);
        }

        let mut files = Vec::new();
        let walker = WalkBuilder::new(root)
            // Include dotfiles: hiding `.github` would misrepresent the tree.
            .hidden(false)
            .git_ignore(true)
            .git_global(true)
            .git_exclude(true)
            // Ignore files apply only when the root is a repository (D38).
            .require_git(true)
            .follow_links(false)
            .build();

        for entry in walker {
            let entry = entry.map_err(|error| CatalogError::Unreadable {
                path: external_text(&root.to_string_lossy()),
                message: external_text(&error.to_string()),
            })?;

            let Some(file_type) = entry.file_type() else {
                continue;
            };
            if !file_type.is_file() {
                continue;
            }

            let path = entry.path();
            if path
                .components()
                .any(|component| component.as_os_str() == ".git")
            {
                continue;
            }

            push_file(&mut files, path.to_path_buf())?;
        }

        files.sort();
        Ok(files)
    }
}

/// Pushes one file, refusing to grow past the shared cap.
fn push_file(files: &mut Vec<PathBuf>, path: PathBuf) -> Result<(), CatalogError> {
    if files.len() >= MAX_CATALOG_ENTRIES {
        return Err(CatalogError::TooManyEntries {
            limit: MAX_CATALOG_ENTRIES,
        });
    }

    files.push(path);
    Ok(())
}

fn walk(directory: &Path, depth: usize, files: &mut Vec<PathBuf>) -> Result<(), CatalogError> {
    if depth > MAX_DEPTH {
        return Ok(());
    }

    let entries = fs::read_dir(directory).map_err(|error| CatalogError::Unreadable {
        path: external_text(&directory.to_string_lossy()),
        message: external_text(&error.to_string()),
    })?;

    for entry in entries {
        let entry = entry.map_err(|error| CatalogError::Unreadable {
            path: external_text(&directory.to_string_lossy()),
            message: external_text(&error.to_string()),
        })?;

        let file_type = entry
            .file_type()
            .map_err(|error| CatalogError::Unreadable {
                path: external_text(&entry.path().to_string_lossy()),
                message: external_text(&error.to_string()),
            })?;

        if file_type.is_symlink() {
            continue;
        }

        let name = entry.file_name();
        if name == ".git" {
            continue;
        }

        let path = entry.path();
        if file_type.is_dir() {
            walk(&path, depth + 1, files)?;
        } else if file_type.is_file() {
            push_file(files, path)?;
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn project() -> tempfile::TempDir {
        let directory = tempfile::tempdir().expect("a temporary directory");
        fs::create_dir_all(directory.path().join("src")).expect("src is creatable");
        fs::create_dir_all(directory.path().join(".git")).expect(".git is creatable");
        fs::create_dir_all(directory.path().join("target")).expect("target is creatable");
        fs::write(directory.path().join("src/main.rs"), "fn main() {}\n")
            .expect("the file is writable");
        fs::write(directory.path().join("README.md"), "# Robin\n").expect("the file is writable");
        fs::write(directory.path().join(".git/config"), "[core]\n").expect("the file is writable");
        fs::write(directory.path().join("target/build.bin"), [0_u8, 1, 2])
            .expect("the file is writable");
        fs::write(directory.path().join(".gitignore"), "target/\n").expect("the file is writable");
        directory
    }

    #[test]
    fn should_list_every_file_except_git_for_the_watched_pane() {
        // Arrange
        let directory = project();

        // Act
        let files = FsCatalog
            .list_all(directory.path())
            .expect("the tree is readable");

        // Assert
        assert!(files.iter().any(|path| path.ends_with("src/main.rs")));
        assert!(files.iter().any(|path| path.ends_with("README.md")));
        assert!(files.iter().any(|path| path.ends_with("target/build.bin")));
        assert!(files.iter().all(|path| !path.ends_with(".git/config")));
    }

    #[test]
    fn should_respect_gitignore_for_the_repository_tree() {
        // Arrange
        let directory = project();
        let status = std::process::Command::new("git")
            .arg("-C")
            .arg(directory.path())
            .args(["init", "--quiet", "-b", "main"])
            .status()
            .expect("git runs");
        assert!(status.success());

        // Act
        let files = FsCatalog
            .list_tree(directory.path())
            .expect("the tree is readable");

        // Assert
        assert!(files.iter().any(|path| path.ends_with("src/main.rs")));
        assert!(files.iter().any(|path| path.ends_with("README.md")));
        assert!(!files.iter().any(|path| path.ends_with("target/build.bin")));
        assert!(!files.iter().any(|path| path.ends_with(".git/config")));
    }

    #[test]
    fn should_not_apply_gitignore_outside_a_repository() {
        // Arrange
        let directory = project();
        // The fixture carries a `.git` directory so the repository test can
        // run; without it the root is not a repository and ignore rules must
        // not apply (D38).
        fs::remove_dir_all(directory.path().join(".git")).expect(".git is removable");

        // Act
        let files = FsCatalog
            .list_tree(directory.path())
            .expect("the tree is readable");

        // Assert
        assert!(files.iter().any(|path| path.ends_with("target/build.bin")));
    }

    #[test]
    fn should_stop_when_the_entry_cap_is_reached() {
        // Arrange
        let mut files = Vec::new();
        for index in 0..MAX_CATALOG_ENTRIES {
            push_file(&mut files, PathBuf::from(index.to_string())).expect("under the cap");
        }

        // Act
        let result = push_file(&mut files, PathBuf::from("overflow"));

        // Assert
        assert_eq!(
            result,
            Err(CatalogError::TooManyEntries {
                limit: MAX_CATALOG_ENTRIES
            })
        );
    }

    #[test]
    fn should_report_a_missing_root() {
        // Arrange
        let directory = tempfile::tempdir().expect("a temporary directory");

        // Act
        let result = FsCatalog.list_all(&directory.path().join("missing"));

        // Assert
        assert_eq!(result, Err(CatalogError::NotFound));
    }
}
