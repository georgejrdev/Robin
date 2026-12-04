//! Parsing of unified diffs produced by `git diff --no-color`.
//!
//! The parser is deliberately forgiving: anything it does not recognise inside
//! a hunk becomes a context line, and malformed input never panics. The diff is
//! rendered by Robin, so the text stored here is the line content without its
//! `+`, `-`, or space marker (SPEC D32, D42).
//!
//! The asymmetry is intentional: [`Hunk::header`] keeps the `@@` prefix so a
//! renderer can emit it verbatim, while [`DiffLine::text`] has its marker
//! removed so the renderer can choose the marker from [`DiffLineKind`]. The
//! `\ No newline at end of file` marker follows the same rule: both the
//! backslash and the separating space are removed from the stored text.

use std::fmt;

/// Largest diff, in bytes, that [`parse`] accepts (SPEC D44, R21).
pub const MAX_DIFF_BYTES: usize = 2 * 1024 * 1024;

/// Largest number of lines that [`parse`] accepts (SPEC D44, R21).
pub const MAX_DIFF_LINES: usize = 20_000;

/// What a line inside a hunk represents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffLineKind {
    /// A line the change adds.
    Added,
    /// A line the change removes.
    Removed,
    /// A line the change keeps unchanged.
    Context,
    /// The `\ No newline at end of file` marker.
    NoNewline,
}

/// One line inside a hunk, without its diff marker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffLine {
    /// The line's role in the change.
    pub kind: DiffLineKind,
    /// The line content, with the marker character removed.
    pub text: String,
}

/// A group of changed and surrounding lines opened by an `@@` header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hunk {
    /// The `@@ -old,count +new,count @@` header line, verbatim.
    pub header: String,
    /// The lines that belong to this hunk, in file order.
    pub lines: Vec<DiffLine>,
}

/// A parsed unified diff, zero or more hunks long.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Diff {
    /// The hunks in the order they appear in the input.
    pub hunks: Vec<Hunk>,
}

impl Diff {
    /// Returns `true` when the input contained no hunk header.
    pub fn is_empty(&self) -> bool {
        self.hunks.is_empty()
    }
}

/// Why a diff was rejected: it is larger than [`MAX_DIFF_BYTES`] or has more
/// lines than [`MAX_DIFF_LINES`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiffTooLarge {
    /// The size of the rejected input, in bytes.
    pub bytes: usize,
    /// The number of lines in the rejected input.
    pub lines: usize,
}

impl fmt::Display for DiffTooLarge {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "diff is too large: {} bytes and {} lines (limits: {} bytes and {} lines)",
            self.bytes, self.lines, MAX_DIFF_BYTES, MAX_DIFF_LINES
        )
    }
}

impl std::error::Error for DiffTooLarge {}

/// Parses `git diff --no-color` output.
///
/// Lines before the first `@@` header (file headers, `index`, `diff --git`) are
/// ignored. A line starting with `@@` opens a hunk and becomes its header.
/// Inside a hunk, `+`, `-`, space, and `\` select the line kind; any other line
/// is context with its text unchanged. The function never panics.
///
/// # Errors
///
/// Returns [`DiffTooLarge`] when the input exceeds [`MAX_DIFF_BYTES`] or
/// [`MAX_DIFF_LINES`]. The byte check runs first because it is the cheapest
/// way to reject a huge input before any line is allocated.
pub fn parse(input: &str) -> Result<Diff, DiffTooLarge> {
    if input.len() > MAX_DIFF_BYTES {
        return Err(DiffTooLarge {
            bytes: input.len(),
            lines: input.lines().count(),
        });
    }

    let lines = input.lines().count();
    if lines > MAX_DIFF_LINES {
        return Err(DiffTooLarge {
            bytes: input.len(),
            lines,
        });
    }

    let mut diff = Diff::default();

    for line in input.lines() {
        if line.starts_with("@@") {
            diff.hunks.push(Hunk {
                header: line.to_owned(),
                lines: Vec::new(),
            });
            continue;
        }

        let Some(hunk) = diff.hunks.last_mut() else {
            continue;
        };

        hunk.lines.push(classify(line));
    }

    Ok(diff)
}

fn classify(line: &str) -> DiffLine {
    let (kind, text) = split_marker(line);

    DiffLine {
        kind,
        text: text.to_owned(),
    }
}

fn split_marker(line: &str) -> (DiffLineKind, &str) {
    if let Some(text) = line.strip_prefix('+') {
        return (DiffLineKind::Added, text);
    }
    if let Some(text) = line.strip_prefix('-') {
        return (DiffLineKind::Removed, text);
    }
    if let Some(text) = line.strip_prefix(' ') {
        return (DiffLineKind::Context, text);
    }
    if let Some(text) = line.strip_prefix('\\') {
        return (
            DiffLineKind::NoNewline,
            text.strip_prefix(' ').unwrap_or(text),
        );
    }

    (DiffLineKind::Context, line)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_return_two_hunks_with_their_lines_when_the_diff_is_well_formed() {
        // Arrange
        let input = "\
diff --git a/src/main.rs b/src/main.rs
index 1111111..2222222 100644
--- a/src/main.rs
+++ b/src/main.rs
@@ -1,3 +1,3 @@ fn main() {
-old call();
+new call();
 unchanged();
@@ -10,2 +10,3 @@
 context();
+added();
";

        // Act
        let diff = parse(input).expect("the diff is within the caps");

        // Assert
        assert_eq!(diff.hunks.len(), 2);
        assert_eq!(
            diff.hunks[0].lines,
            [
                DiffLine {
                    kind: DiffLineKind::Removed,
                    text: "old call();".to_owned(),
                },
                DiffLine {
                    kind: DiffLineKind::Added,
                    text: "new call();".to_owned(),
                },
                DiffLine {
                    kind: DiffLineKind::Context,
                    text: "unchanged();".to_owned(),
                },
            ]
        );
        assert_eq!(diff.hunks[1].header, "@@ -10,2 +10,3 @@");
        assert_eq!(
            diff.hunks[1].lines.last(),
            Some(&DiffLine {
                kind: DiffLineKind::Added,
                text: "added();".to_owned(),
            })
        );
    }

    #[test]
    fn should_return_no_hunk_when_the_input_is_empty() {
        // Act
        let diff = parse("").expect("empty input is within the caps");

        // Assert
        assert!(diff.is_empty());
    }

    #[test]
    fn should_strip_the_marker_when_the_diff_reports_no_newline_at_end_of_file() {
        // Arrange
        let input = "\
@@ -1 +1 @@
-old
\\ No newline at end of file
+new
";

        // Act
        let diff = parse(input).expect("the diff is within the caps");

        // Assert
        assert_eq!(
            diff.hunks[0].lines,
            [
                DiffLine {
                    kind: DiffLineKind::Removed,
                    text: "old".to_owned(),
                },
                DiffLine {
                    kind: DiffLineKind::NoNewline,
                    text: "No newline at end of file".to_owned(),
                },
                DiffLine {
                    kind: DiffLineKind::Added,
                    text: "new".to_owned(),
                },
            ]
        );
    }

    #[test]
    fn should_keep_the_last_line_when_it_has_no_trailing_newline() {
        // Arrange
        let input = "@@ -1 +1 @@\n+last line without newline";

        // Act
        let diff = parse(input).expect("the diff is within the caps");

        // Assert
        assert_eq!(
            diff.hunks[0].lines,
            [DiffLine {
                kind: DiffLineKind::Added,
                text: "last line without newline".to_owned(),
            }]
        );
    }

    #[test]
    fn should_treat_the_line_as_context_when_it_has_no_known_marker() {
        // Arrange
        let input = "@@ -1 +1 @@\nno marker here\n";

        // Act
        let diff = parse(input).expect("the diff is within the caps");

        // Assert
        assert_eq!(
            diff.hunks[0].lines,
            [DiffLine {
                kind: DiffLineKind::Context,
                text: "no marker here".to_owned(),
            }]
        );
    }

    #[test]
    fn should_ignore_the_preamble_when_the_diff_starts_with_file_headers() {
        // Arrange
        let input = "diff --git a/a b/a\nindex 1..2 100644\n--- a/a\n+++ b/a\n";

        // Act
        let diff = parse(input).expect("the diff is within the caps");

        // Assert
        assert!(diff.is_empty());
    }

    #[test]
    fn should_reject_the_input_when_the_diff_exceeds_the_byte_cap() {
        // Arrange
        let input = "x".repeat(MAX_DIFF_BYTES + 1);

        // Act
        let result = parse(&input);

        // Assert
        let error = result.expect_err("the input exceeds the byte cap");
        assert_eq!(error.bytes, MAX_DIFF_BYTES + 1);
    }

    #[test]
    fn should_reject_the_input_when_the_diff_exceeds_the_line_cap() {
        // Arrange
        let input = "x\n".repeat(MAX_DIFF_LINES + 1);

        // Act
        let result = parse(&input);

        // Assert
        let error = result.expect_err("the input exceeds the line cap");
        assert_eq!(error.lines, MAX_DIFF_LINES + 1);
    }

    #[test]
    fn should_strip_the_carriage_return_when_the_diff_uses_crlf_endings() {
        // Arrange
        let input = "@@ -1 +1 @@\r\n-old\r\n+new\r\n";

        // Act
        let diff = parse(input).expect("the diff is within the caps");

        // Assert
        assert_eq!(
            diff.hunks[0].lines,
            [
                DiffLine {
                    kind: DiffLineKind::Removed,
                    text: "old".to_owned(),
                },
                DiffLine {
                    kind: DiffLineKind::Added,
                    text: "new".to_owned(),
                },
            ]
        );
    }
}
