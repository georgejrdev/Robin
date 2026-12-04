//! The single audited gate for text that came from outside the process.
//!
//! File names, `git` output, diff content, and translator output can all carry
//! terminal escape sequences. A crafted `ESC ]0;title BEL` renames the terminal
//! window; `ESC ]52;c;… BEL` writes the clipboard; `CSI` sequences can move the
//! cursor or clear the screen. In a TUI that is the equivalent of remote code
//! execution, so every external string passes through [`external_text`] before
//! it reaches the renderer (SPEC D43).

/// Removes terminal control characters from externally sourced text.
///
/// C0 controls (U+0000–U+001F) are removed except newline (U+000A) and tab
/// (U+0009); DEL (U+007F) and the C1 controls (U+0080–U+009F) are removed too.
/// Every other character is preserved byte-for-byte, including emoji, CJK,
/// right-to-left text, and combining marks.
pub fn external_text(input: &str) -> String {
    if !input.chars().any(is_removed) {
        return input.to_owned();
    }

    input
        .chars()
        .filter(|character| !is_removed(*character))
        .collect()
}

/// Removes every control character and Unicode format character.
///
/// Use this for a value that occupies exactly one terminal row, such as a file
/// name, so a crafted name cannot forge extra rows or reorder its own glyphs
/// with bidi controls. Multi-line messages keep using [`external_text`], which
/// preserves right-to-left text.
pub fn single_line(input: &str) -> String {
    if !input
        .chars()
        .any(|character| is_control(character) || is_format(character))
    {
        return input.to_owned();
    }

    input
        .chars()
        .filter(|character| !is_control(*character) && !is_format(*character))
        .collect()
}

fn is_removed(character: char) -> bool {
    is_control(character) && character != '\n' && character != '\t'
}

fn is_control(character: char) -> bool {
    matches!(
        character,
        '\u{0000}'..='\u{001F}' | '\u{007F}' | '\u{0080}'..='\u{009F}'
    )
}

/// Returns `true` for format characters that can reorder or hide glyphs.
///
/// These are Unicode `Cf` characters with a known spoofing use: bidi controls,
/// zero-width joiners, the BOM, soft hyphen, and tag characters. Letters in
/// right-to-left scripts are not format characters and stay untouched.
fn is_format(character: char) -> bool {
    matches!(
        character,
        '\u{00AD}'
            | '\u{061C}'
            | '\u{180E}'
            | '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{2064}'
            | '\u{2066}'..='\u{2069}'
            | '\u{FEFF}'
            | '\u{FFF9}'..='\u{FFFB}'
            | '\u{E0001}'
            | '\u{E0020}'..='\u{E007F}'
    )
}

#[cfg(test)]
mod tests {
    use super::{external_text, single_line};

    #[test]
    fn should_remove_a_newline_when_a_value_must_stay_on_one_row() {
        // Arrange
        let input = "x\n[1] - File tree\t";

        // Act
        let sanitized = single_line(input);

        // Assert
        assert_eq!(sanitized, "x[1] - File tree");
    }

    #[test]
    fn should_remove_a_bidi_override_when_a_value_must_stay_on_one_row() {
        // Arrange
        let input = "safe\u{202E}gnp.exe";

        // Act
        let sanitized = single_line(input);

        // Assert
        assert_eq!(sanitized, "safegnp.exe");
    }

    #[test]
    fn should_keep_right_to_left_text_in_a_single_line() {
        // Arrange
        let input = "مرحبا.rs";

        // Act
        let sanitized = single_line(input);

        // Assert
        assert_eq!(sanitized, input);
    }

    #[test]
    fn should_strip_the_sequence_when_text_carries_a_title_injection() {
        // Arrange
        let input = "\u{1b}]0;pwned\u{7}";

        // Act
        let sanitized = external_text(input);

        // Assert
        assert_eq!(sanitized, "]0;pwned");
    }

    #[test]
    fn should_strip_the_sequence_when_text_carries_colour_codes() {
        // Arrange
        let input = "\u{1b}[31mred\u{1b}[0m";

        // Act
        let sanitized = external_text(input);

        // Assert
        assert_eq!(sanitized, "[31mred[0m");
    }

    #[test]
    fn should_keep_whitespace_when_the_text_has_newlines_and_tabs() {
        // Arrange
        let input = "line one\n\tline two";

        // Act
        let sanitized = external_text(input);

        // Assert
        assert_eq!(sanitized, input);
    }

    #[test]
    fn should_keep_the_text_when_it_contains_cjk_and_emoji() {
        // Arrange
        let input = "日本語 🦀 Robin";

        // Act
        let sanitized = external_text(input);

        // Assert
        assert_eq!(sanitized, input);
    }

    #[test]
    fn should_remove_del_and_c1_controls_when_they_appear() {
        // Arrange
        let input = "a\u{7f}b\u{9b}c";

        // Act
        let sanitized = external_text(input);

        // Assert
        assert_eq!(sanitized, "abc");
    }

    #[test]
    fn should_return_empty_when_the_text_is_only_an_escape() {
        assert_eq!(external_text("\u{1b}"), "");
    }

    #[test]
    fn should_remove_the_carriage_return_when_the_text_also_has_newline_and_tab() {
        // Arrange
        let input = "a\r\nb\tc";

        // Act
        let sanitized = external_text(input);

        // Assert
        assert_eq!(sanitized, "a\nb\tc");
    }

    #[test]
    fn should_remove_c1_controls_when_they_appear_individually() {
        // Arrange
        let input = "a\u{85}b\u{9b}c";

        // Act
        let sanitized = external_text(input);

        // Assert
        assert_eq!(sanitized, "abc");
    }

    #[test]
    fn should_return_empty_when_every_character_is_removed() {
        assert_eq!(external_text("\u{0}\u{1b}\u{7f}\u{9b}"), "");
    }

    #[test]
    fn should_remove_nul_when_it_appears_in_the_text() {
        assert_eq!(external_text("a\u{0}b"), "ab");
    }

    #[test]
    fn should_stay_empty_when_the_input_is_empty() {
        assert_eq!(external_text(""), "");
    }

    #[test]
    fn should_keep_the_bytes_when_the_text_has_no_control_characters() {
        // Arrange
        let input = "ordinary ASCII — and an em dash";

        // Act
        let sanitized = external_text(input);

        // Assert
        assert_eq!(sanitized, input);
    }
}
