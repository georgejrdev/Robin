//! `git` subprocess adapter for panes `[4]` and `[5]` (D23, D32).
//!
//! Fixed argv, no shell. `git -C <root> …` is read-only by construction: only
//! `status` and `log` are ever run. Each call has a two-second deadline and a
//! one-mebibyte cap (D44); the domain type sanitises the text afterwards (D43).

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use robin_core::diff::{self, Diff};
use robin_core::git::{Git, GitError, GitLog, GitStatus};
use robin_core::sanitize::external_text;

use crate::process::{self, Captured, ProcessError};

/// The git timeout required by D23.
const GIT_TIMEOUT: Duration = Duration::from_secs(2);

/// The git output cap required by D44.
const GIT_CAP: usize = 1024 * 1024;

/// Runs `git` against one repository root.
#[derive(Debug, Clone)]
pub struct GitCli {
    root: PathBuf,
    program: OsString,
    timeout: Duration,
    cap: usize,
}

impl GitCli {
    /// Creates an adapter for the repository at `root`.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            program: OsString::from("git"),
            timeout: GIT_TIMEOUT,
            cap: GIT_CAP,
        }
    }

    #[cfg(test)]
    fn with_limits(
        root: impl Into<PathBuf>,
        program: impl Into<OsString>,
        timeout: Duration,
        cap: usize,
    ) -> Self {
        Self {
            root: root.into(),
            program: program.into(),
            timeout,
            cap,
        }
    }

    fn run(&self, args: &[&str]) -> Result<Captured, GitError> {
        self.run_paths(&self.root, args, &[])
    }

    fn run_with(
        &self,
        root: &Path,
        args: &[&str],
        path: Option<&Path>,
    ) -> Result<Captured, GitError> {
        match path {
            Some(path) => self.run_paths(root, args, &[path]),
            None => self.run_paths(root, args, &[]),
        }
    }

    fn run_paths(&self, root: &Path, args: &[&str], paths: &[&Path]) -> Result<Captured, GitError> {
        let mut command = Command::new(&self.program);
        command
            .arg("-C")
            .arg(root)
            // A repository may configure `core.fsmonitor`; a read-only query
            // must not run it.
            .arg("-c")
            .arg("core.fsmonitor=false")
            // `--` ends option parsing, not pathspec parsing: a file named
            // `:(icase)x` would otherwise be read as a pattern.
            .arg("--literal-pathspecs")
            .args(args);
        for path in paths {
            command.arg(path);
        }

        // `-C` sets the working directory, but an inherited `GIT_DIR` and
        // friends would still override it. Do not let the caller's repository
        // leak into a query about another one.
        for variable in [
            "GIT_DIR",
            "GIT_WORK_TREE",
            "GIT_INDEX_FILE",
            "GIT_OBJECT_DIRECTORY",
            "GIT_ALTERNATE_OBJECT_DIRECTORIES",
            "GIT_EXTERNAL_DIFF",
            "GIT_CONFIG",
            "GIT_CONFIG_COUNT",
        ] {
            command.env_remove(variable);
        }

        match process::run(command, None, self.timeout, self.cap) {
            Ok(captured) => Ok(captured),
            Err(ProcessError::Spawn(error)) => Err(GitError::Unavailable {
                message: external_text(&error.to_string()),
            }),
            Err(ProcessError::Wait(error)) => Err(GitError::Unavailable {
                message: external_text(&error.to_string()),
            }),
            Err(ProcessError::Timeout) => Err(GitError::Timeout),
        }
    }

    /// Returns the root of the repository that contains `path`, if any.
    ///
    /// The watched folder may be a different repository from the session root
    /// (D38), so the diff cannot assume `self.root` (D71).
    fn repository_of(&self, path: &Path) -> Result<Option<PathBuf>, GitError> {
        let directory = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or(&self.root);

        // A file whose parent disappeared between the catalog listing and the
        // diff is no longer in a repository Robin can resolve.
        if !directory.is_dir() {
            return Ok(None);
        }

        let captured = self.run_paths(directory, &["rev-parse", "--show-toplevel"], &[])?;
        if !captured.status.success() {
            let stderr = String::from_utf8_lossy(&captured.stderr);
            if stderr.contains("not a git repository")
                || stderr.contains("must be run in a work tree")
            {
                return Ok(None);
            }
            return Err(failure(&captured));
        }

        let text = decoded(&captured)?;
        let root = text.trim();
        if root.is_empty() {
            return Ok(None);
        }

        Ok(Some(PathBuf::from(root)))
    }

    /// Returns `true` when `path` is not tracked by the repository at `root`.
    fn is_untracked(&self, root: &Path, path: &Path) -> Result<bool, GitError> {
        let captured = self.run_with(root, &["ls-files", "--error-unmatch", "--"], Some(path))?;
        if captured.status.success() {
            return Ok(false);
        }
        if captured.status.code() == Some(1) {
            return Ok(true);
        }

        Err(failure(&captured))
    }

    /// Diffs `path`, which is relative to `root`.
    fn diff_in(&self, root: &Path, path: &Path) -> Result<Diff, GitError> {
        // `--` terminates option parsing, so a path that starts with `-` is
        // still a path. Both flags keep the output stable and machine-readable.
        // `--no-textconv` stops a repository-configured textconv command from
        // running. Clean filters are still applied by git; a watched
        // repository is therefore trusted (see the security note in README).
        let captured = self.run_with(
            root,
            &["diff", "--no-color", "--no-ext-diff", "--no-textconv", "--"],
            Some(path),
        )?;
        if !captured.status.success() {
            return Err(failure(&captured));
        }

        let text = decoded(&captured)?;
        if !text.is_empty() {
            return diff::parse(&text).map_err(|_| GitError::TooLarge);
        }

        // `git diff` never shows an untracked file. When the path is untracked,
        // diff it against `/dev/null` so a new file is reviewed as all-added
        // (Kickoff D32). `--no-index` exits 1 when the files differ, which is
        // the expected outcome here.
        if self.is_untracked(root, path)? {
            let captured = self.run_paths(
                root,
                &[
                    "diff",
                    "--no-color",
                    "--no-ext-diff",
                    "--no-textconv",
                    "--no-index",
                    "--",
                ],
                &[Path::new("/dev/null"), path],
            )?;
            if captured.status.code() != Some(1) && !captured.status.success() {
                return Err(failure(&captured));
            }

            let text = decoded(&captured)?;
            return diff::parse(&text).map_err(|_| GitError::TooLarge);
        }

        Ok(Diff::default())
    }
}

impl Git for GitCli {
    fn status(&self) -> Result<GitStatus, GitError> {
        let captured = self.run(&["status", "--short", "--branch"])?;
        if !captured.status.success() {
            return Err(failure(&captured));
        }

        let text = decoded(&captured)?;
        Ok(parse_status(&text))
    }

    fn log(&self) -> Result<GitLog, GitError> {
        let captured = self.run(&["log", "--oneline", "-n", "50"])?;
        if !captured.status.success() {
            let stderr = String::from_utf8_lossy(&captured.stderr);
            if stderr.contains("does not have any commits yet") {
                return Ok(GitLog::default());
            }
            return Err(failure(&captured));
        }

        let text = decoded(&captured)?;
        Ok(GitLog::new(text.lines().map(str::to_owned).collect()))
    }

    fn diff(&self, path: &Path) -> Result<Diff, GitError> {
        // Resolve the repository that actually contains the file: `[2]` may
        // watch a folder outside the session repository (D38, D71).
        let Some(root) = self.repository_of(path)? else {
            return Err(GitError::NotARepository);
        };
        let relative = relative_to(&root, path).ok_or(GitError::NotARepository)?;

        self.diff_in(&root, &relative)
    }
}

/// Returns `path` relative to `root`, or `None` when it is not inside it.
///
/// `git rev-parse --show-toplevel` resolves symlinks, so a watched root that
/// contained one would not match a raw `strip_prefix`. The canonical fallback
/// keeps that case working.
fn relative_to(root: &Path, path: &Path) -> Option<PathBuf> {
    if let Ok(relative) = path.strip_prefix(root)
        && !relative.as_os_str().is_empty()
    {
        return Some(relative.to_path_buf());
    }

    let name = path.file_name()?;
    let directory = path.parent()?.canonicalize().ok()?;
    let root = root.canonicalize().ok()?;
    let relative = directory.join(name);
    let relative = relative.strip_prefix(&root).ok()?;
    if relative.as_os_str().is_empty() {
        return None;
    }

    Some(relative.to_path_buf())
}

fn decoded(captured: &Captured) -> Result<String, GitError> {
    if captured.stdout_truncated {
        return Err(GitError::TooLarge);
    }

    Ok(String::from_utf8_lossy(&captured.stdout).into_owned())
}

fn failure(captured: &Captured) -> GitError {
    let stderr = String::from_utf8_lossy(&captured.stderr);
    if stderr.contains("not a git repository") {
        return GitError::NotARepository;
    }

    let message = external_text(stderr.trim());
    if message.is_empty() {
        return GitError::Unavailable {
            message: "git exited with an error".to_owned(),
        };
    }

    let message = if captured.stderr_truncated {
        format!("{message} (truncated)")
    } else {
        message
    };

    GitError::Unavailable { message }
}

fn parse_status(text: &str) -> GitStatus {
    let mut branch = None;
    let mut entries = Vec::new();

    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("## ") {
            branch = Some(parse_branch(rest));
            continue;
        }

        if !line.is_empty() {
            entries.push(line.to_owned());
        }
    }

    GitStatus::new(branch, entries)
}

fn parse_branch(rest: &str) -> String {
    if let Some(name) = rest.strip_prefix("No commits yet on ") {
        return name.trim().to_owned();
    }

    let name = rest.split("...").next().unwrap_or(rest);
    name.split_whitespace().next().unwrap_or(name).to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;

    fn git(directory: &Path, args: &[&str]) {
        let status = Command::new("git")
            .arg("-C")
            .arg(directory)
            .args(["-c", "user.name=Robin Test"])
            .args(["-c", "user.email=robin@example.invalid"])
            .args(args)
            .status()
            .expect("git runs in the test");
        assert!(status.success(), "git {args:?} failed");
    }

    fn repository() -> tempfile::TempDir {
        let directory = tempfile::tempdir().expect("a temporary directory");
        git(directory.path(), &["init", "--quiet", "-b", "main"]);
        directory
    }

    fn fake_program(directory: &Path, body: &str) -> PathBuf {
        let path = directory.join("git");
        fs::write(&path, format!("#!/bin/sh\n{body}\n")).expect("the stub is writable");
        let mut permissions = fs::metadata(&path).expect("the stub exists").permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&path, permissions).expect("the stub is executable");

        path
    }

    #[test]
    fn should_report_the_branch_when_the_repository_is_clean() {
        // Arrange
        let directory = repository();

        // Act
        let status = GitCli::new(directory.path())
            .status()
            .expect("the repository is readable");

        // Assert
        assert_eq!(status.branch(), Some("main"));
        assert!(status.entries().is_empty());
    }

    #[test]
    fn should_match_rev_parse_when_reporting_the_branch() {
        // Arrange
        let directory = repository();
        git(
            directory.path(),
            &["commit", "--allow-empty", "-m", "initial"],
        );
        let output = Command::new("git")
            .arg("-C")
            .arg(directory.path())
            .args(["rev-parse", "--abbrev-ref", "HEAD"])
            .output()
            .expect("rev-parse runs");
        let expected = String::from_utf8_lossy(&output.stdout).trim().to_owned();

        // Act
        let status = GitCli::new(directory.path())
            .status()
            .expect("the repository is readable");

        // Assert
        assert_eq!(status.branch(), Some(expected.as_str()));
    }

    #[test]
    fn should_list_the_change_when_a_file_is_untracked() {
        // Arrange
        let directory = repository();
        fs::write(directory.path().join("notes.txt"), "hello").expect("the file is writable");

        // Act
        let status = GitCli::new(directory.path())
            .status()
            .expect("the repository is readable");

        // Assert
        assert!(status.entries().iter().any(|entry| entry == "?? notes.txt"));
    }

    #[test]
    fn should_report_the_log_when_the_repository_has_a_commit() {
        // Arrange
        let directory = repository();
        git(
            directory.path(),
            &["commit", "--allow-empty", "-m", "initial"],
        );

        // Act
        let log = GitCli::new(directory.path())
            .log()
            .expect("the history is readable");

        // Assert
        assert_eq!(log.entries().len(), 1);
        assert!(log.entries()[0].contains("initial"));
    }

    #[test]
    fn should_return_an_empty_log_when_there_are_no_commits() {
        // Arrange
        let directory = repository();

        // Act
        let log = GitCli::new(directory.path())
            .log()
            .expect("an empty history is not an error");

        // Assert
        assert!(log.is_empty());
    }

    #[test]
    fn should_report_not_a_repository_when_the_directory_is_outside_git() {
        // Arrange
        let directory = tempfile::tempdir().expect("a temporary directory");

        // Act
        let result = GitCli::new(directory.path()).status();

        // Assert
        assert_eq!(result, Err(GitError::NotARepository));
    }

    #[test]
    fn should_report_unavailable_when_git_cannot_be_started() {
        // Arrange
        let directory = tempfile::tempdir().expect("a temporary directory");

        // Act
        let result = GitCli::with_limits(
            directory.path(),
            "/nonexistent/git",
            Duration::from_millis(50),
            1024,
        )
        .status();

        // Assert
        assert!(matches!(result, Err(GitError::Unavailable { .. })));
    }

    #[test]
    fn should_report_too_large_when_the_output_exceeds_the_cap() {
        // Arrange
        let directory = tempfile::tempdir().expect("a temporary directory");
        let program = fake_program(directory.path(), "head -c 2000000 /dev/zero | tr '\\0' 'x'");
        let adapter = GitCli::with_limits(directory.path(), program, Duration::from_secs(2), 1024);

        // Act
        let result = adapter.status();

        // Assert
        assert_eq!(result, Err(GitError::TooLarge));
    }

    #[test]
    fn should_report_timeout_when_git_outlives_the_deadline() {
        // Arrange
        let directory = tempfile::tempdir().expect("a temporary directory");
        let program = fake_program(directory.path(), "sleep 5");
        let adapter =
            GitCli::with_limits(directory.path(), program, Duration::from_millis(50), 1024);

        // Act
        let result = adapter.status();

        // Assert
        assert_eq!(result, Err(GitError::Timeout));
    }

    #[test]
    fn should_strip_an_escape_sequence_when_git_echoes_a_crafted_file_name() {
        // Arrange
        let directory = tempfile::tempdir().expect("a temporary directory");
        let program = fake_program(directory.path(), "printf '?? \\033]0;pwned\\007.rs\\n'");
        let adapter = GitCli::with_limits(directory.path(), program, Duration::from_secs(2), 1024);

        // Act
        let status = adapter.status().expect("the stub exits successfully");

        // Assert
        assert_eq!(status.entries(), ["?? ]0;pwned.rs"]);
    }

    #[test]
    fn should_parse_the_diff_when_a_tracked_file_changes() {
        // Arrange
        let directory = repository();
        let path = directory.path().join("notes.txt");
        fs::write(&path, "one\n").expect("the file is writable");
        git(directory.path(), &["add", "-A"]);
        git(directory.path(), &["commit", "-m", "add notes"]);
        fs::write(&path, "two\n").expect("the file is writable");

        // Act
        let diff = GitCli::new(directory.path())
            .diff(&path)
            .expect("the diff is readable");

        // Assert
        assert!(!diff.is_empty());
        let kinds: Vec<_> = diff
            .hunks
            .iter()
            .flat_map(|hunk| &hunk.lines)
            .map(|line| line.kind)
            .collect();
        assert!(kinds.contains(&robin_core::diff::DiffLineKind::Added));
        assert!(kinds.contains(&robin_core::diff::DiffLineKind::Removed));
    }

    #[test]
    fn should_return_an_empty_diff_when_a_tracked_file_is_unchanged() {
        // Arrange
        let directory = repository();
        let path = directory.path().join("notes.txt");
        fs::write(&path, "one\n").expect("the file is writable");
        git(directory.path(), &["add", "-A"]);
        git(directory.path(), &["commit", "-m", "add notes"]);

        // Act
        let diff = GitCli::new(directory.path())
            .diff(&path)
            .expect("an unchanged file is not an error");

        // Assert
        assert!(diff.is_empty());
    }

    #[test]
    fn should_treat_a_leading_dash_as_a_path_when_diffing() {
        // Arrange
        let directory = repository();
        let path = directory.path().join("-dash.txt");
        fs::write(&path, "one\n").expect("the file is writable");
        git(directory.path(), &["add", "-A"]);
        git(directory.path(), &["commit", "-m", "add dash"]);
        fs::write(&path, "two\n").expect("the file is writable");

        // Act
        let diff = GitCli::new(directory.path())
            .diff(&path)
            .expect("the path is not read as an option");

        // Assert
        assert!(!diff.is_empty());
    }

    #[test]
    fn should_show_an_untracked_file_as_all_added() {
        // Arrange
        let directory = repository();
        let path = directory.path().join("new.txt");
        fs::write(&path, "hello\n").expect("the file is writable");

        // Act
        let diff = GitCli::new(directory.path())
            .diff(&path)
            .expect("an untracked file is not an error");

        // Assert
        assert!(!diff.is_empty());
        let lines: Vec<_> = diff.hunks.iter().flat_map(|hunk| &hunk.lines).collect();
        assert!(lines.iter().any(|line| {
            line.kind == robin_core::diff::DiffLineKind::Added && line.text == "hello"
        }));
    }

    #[test]
    fn should_diff_a_file_in_another_repository() {
        // Arrange: the adapter is rooted in one repository while the file
        // lives in a second one, as `--watch` allows (D38, D71).
        let session = repository();
        let other = repository();
        let path = other.path().join("notes.txt");
        fs::write(&path, "one\n").expect("the file is writable");
        git(other.path(), &["add", "-A"]);
        git(other.path(), &["commit", "-m", "add notes"]);
        fs::write(&path, "two\n").expect("the file is writable");

        // Act
        let diff = GitCli::new(session.path())
            .diff(&path)
            .expect("the other repository is readable");

        // Assert
        let lines: Vec<_> = diff.hunks.iter().flat_map(|hunk| &hunk.lines).collect();
        assert!(lines.iter().any(|line| {
            line.kind == robin_core::diff::DiffLineKind::Added && line.text == "two"
        }));
    }

    #[test]
    fn should_diff_a_file_in_a_nested_directory() {
        // Arrange
        let directory = repository();
        let nested = directory.path().join("src");
        fs::create_dir(&nested).expect("the directory is creatable");
        let path = nested.join("main.rs");
        fs::write(&path, "one\n").expect("the file is writable");
        git(directory.path(), &["add", "-A"]);
        git(directory.path(), &["commit", "-m", "add nested"]);
        fs::write(&path, "two\n").expect("the file is writable");

        // Act
        let diff = GitCli::new(directory.path())
            .diff(&path)
            .expect("the nested file is diffable");

        // Assert
        assert!(!diff.is_empty());
    }

    #[test]
    fn should_report_not_a_repository_when_the_parent_directory_is_gone() {
        // Arrange
        let directory = repository();
        let parent = directory.path().join("gone");
        fs::create_dir(&parent).expect("the directory is creatable");
        let path = parent.join("notes.txt");
        fs::write(&path, "hello\n").expect("the file is writable");
        fs::remove_dir_all(&parent).expect("the directory is removable");

        // Act
        let result = GitCli::new(directory.path()).diff(&path);

        // Assert
        assert_eq!(result, Err(GitError::NotARepository));
    }

    #[test]
    fn should_report_not_a_repository_when_the_file_is_outside_git() {
        // Arrange
        let directory = tempfile::tempdir().expect("a temporary directory");
        let path = directory.path().join("notes.txt");
        fs::write(&path, "hello\n").expect("the file is writable");

        // Act
        let result = GitCli::new(directory.path()).diff(&path);

        // Assert
        assert_eq!(result, Err(GitError::NotARepository));
    }
}
