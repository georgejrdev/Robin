//! Read-only repository state for panes `[4]` and `[5]`.
//!
//! The panes are display-only (R14): the port has no mutating operation, and
//! the adapter runs `git` with a fixed argv, never a shell. Output is capped
//! before it reaches the domain (D44), and every string is sanitised here so a
//! crafted file name cannot reach the terminal (D43).

use std::fmt;
use std::path::Path;

use crate::diff::Diff;
use crate::sanitize::single_line;

/// The branch and short status shown in `[4]`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GitStatus {
    branch: Option<String>,
    entries: Vec<String>,
}

impl GitStatus {
    /// Builds a status, sanitising the branch and every entry.
    pub fn new(branch: Option<String>, entries: Vec<String>) -> Self {
        Self {
            branch: branch.map(|branch| single_line(&branch)),
            entries: entries
                .into_iter()
                .map(|entry| single_line(&entry))
                .collect(),
        }
    }

    /// Returns the current branch name, when `git` reported one.
    pub fn branch(&self) -> Option<&str> {
        self.branch.as_deref()
    }

    /// Returns the `git status --short` lines, marker included.
    pub fn entries(&self) -> &[String] {
        &self.entries
    }

    /// Returns `true` when there is neither a branch nor an entry.
    pub fn is_empty(&self) -> bool {
        self.branch.is_none() && self.entries.is_empty()
    }
}

/// The oneline log shown in `[5]`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GitLog {
    entries: Vec<String>,
}

impl GitLog {
    /// Builds a log, sanitising every entry.
    pub fn new(entries: Vec<String>) -> Self {
        Self {
            entries: entries
                .into_iter()
                .map(|entry| single_line(&entry))
                .collect(),
        }
    }

    /// Returns the `git log --oneline` lines.
    pub fn entries(&self) -> &[String] {
        &self.entries
    }

    /// Returns `true` when the history has no entries.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Why a git query failed, with a cause and a next action (R22).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitError {
    /// The working directory is not inside a repository.
    NotARepository,
    /// `git` did not answer within the adapter's timeout.
    Timeout,
    /// The output exceeded the adapter's cap.
    TooLarge,
    /// `git` could not be started, usually because it is not installed.
    Unavailable {
        /// A short, sanitised explanation.
        message: String,
    },
}

impl fmt::Display for GitError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::NotARepository => {
                "this directory is not a git repository; open Robin inside one or pass --watch"
            }
            Self::Timeout => "git did not answer in time; check for an index lock and retry",
            Self::TooLarge => {
                "git output is too large to display; narrow the query or use git directly"
            }
            Self::Unavailable { .. } => {
                "git is not available; install git to see the status and log panes"
            }
        };

        formatter.write_str(message)
    }
}

impl std::error::Error for GitError {}

/// Read-only access to a repository.
pub trait Git: Send + Sync {
    /// Returns the branch and the `git status --short` lines.
    fn status(&self) -> Result<GitStatus, GitError>;

    /// Returns up to fifty `git log --oneline` lines.
    fn log(&self) -> Result<GitLog, GitError>;

    /// Returns the parsed diff for one absolute path (D32, D71).
    ///
    /// The adapter resolves the repository that contains `path`, then runs
    /// `git -C <that repository> diff --no-color --no-ext-diff -- <relative>`
    /// and caps the output at the D44 limits. A path outside every repository
    /// yields [`GitError::NotARepository`]. An unchanged or untracked path
    /// yields an empty diff or an all-added diff, not an error.
    fn diff(&self, path: &Path) -> Result<Diff, GitError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_strip_control_characters_when_building_a_status() {
        // Act
        let status = GitStatus::new(
            Some("ma\u{1b}in".to_owned()),
            vec!["?? \u{1b}]0;pwned\u{7}.rs".to_owned()],
        );

        // Assert
        assert_eq!(status.branch(), Some("main"));
        assert_eq!(status.entries(), ["?? ]0;pwned.rs"]);
    }

    #[test]
    fn should_report_empty_when_the_status_has_no_fields() {
        assert!(GitStatus::new(None, Vec::new()).is_empty());
    }

    #[test]
    fn should_strip_control_characters_when_building_a_log() {
        // Act
        let log = GitLog::new(vec!["abc123 \u{9b}31mred".to_owned()]);

        // Assert
        assert_eq!(log.entries(), ["abc123 31mred"]);
    }
}
