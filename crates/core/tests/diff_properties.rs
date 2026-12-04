//! Property coverage for the unified-diff parser.
//!
//! Two invariants: arbitrary text within the caps becomes a `Diff` without a
//! panic, and rendering a parsed diff then parsing it again reproduces the same
//! model (SPEC D42).

use proptest::collection::vec;
use proptest::prelude::*;
use robin_core::diff::{self, Diff, DiffLineKind};

proptest! {
    #[test]
    fn should_return_a_diff_when_parsing_arbitrary_text(text in bounded_text()) {
        // Act
        let parsed = diff::parse(&text).expect("the generated text is within the caps");

        // Assert
        prop_assert!(parsed.hunks.len() <= text.lines().count());
    }

    #[test]
    fn should_round_trip_when_rendering_and_reparsing(text in bounded_text()) {
        // Arrange
        let first = diff::parse(&text).expect("the generated text is within the caps");

        // Act
        let rendered = render(&first);
        let second = diff::parse(&rendered).expect("the rendered diff is within the caps");

        // Assert
        prop_assert_eq!(second, first);
    }
}

fn bounded_text() -> impl Strategy<Value = String> {
    vec(any::<char>(), 0..1024).prop_map(|characters| characters.into_iter().collect())
}

fn render(diff: &Diff) -> String {
    let mut output = String::new();

    for hunk in &diff.hunks {
        output.push_str(&hunk.header);
        output.push('\n');
        for line in &hunk.lines {
            output.push_str(marker(line.kind));
            output.push_str(&line.text);
            output.push('\n');
        }
    }

    output
}

fn marker(kind: DiffLineKind) -> &'static str {
    match kind {
        DiffLineKind::Added => "+",
        DiffLineKind::Removed => "-",
        DiffLineKind::Context => " ",
        DiffLineKind::NoNewline => "\\ ",
    }
}
