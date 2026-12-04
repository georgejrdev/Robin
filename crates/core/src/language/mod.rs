//! Languages offered by the translator.
//!
//! The table is embedded (SPEC D59): the process never runs `trans -list-all`.
//! A [`LanguageCode`] is the value passed verbatim to `trans`; no case folding,
//! subtag stripping, or aliasing happens here (SPEC D67).

mod table;

use std::fmt;

pub use table::{LANGUAGES, all, default_source, default_target, find, search};

/// An identifier accepted by `trans`, such as `pt-BR` or `zh-CN`.
///
/// Construction validates the value: a code is never empty and never contains
/// whitespace or control characters. Equality and hashing are by value, so a
/// code is safe as a map key.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LanguageCode(String);

impl LanguageCode {
    /// Parses a language code, rejecting empty input and whitespace or control
    /// characters.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidLanguageCode`] when the input is empty or contains a
    /// character that cannot belong to a code.
    pub fn parse(raw: &str) -> Result<Self, InvalidLanguageCode> {
        if raw.is_empty() {
            return Err(InvalidLanguageCode::Empty);
        }
        if raw.starts_with('-') {
            return Err(InvalidLanguageCode::LeadingDash);
        }
        if raw
            .chars()
            .any(|character| character.is_whitespace() || character.is_control())
        {
            return Err(InvalidLanguageCode::InvalidCharacter);
        }

        Ok(Self(raw.to_owned()))
    }

    /// Returns the code as a string slice, exactly as `trans` expects it.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for LanguageCode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl AsRef<str> for LanguageCode {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl TryFrom<&str> for LanguageCode {
    type Error = InvalidLanguageCode;

    fn try_from(raw: &str) -> Result<Self, Self::Error> {
        Self::parse(raw)
    }
}

/// Why a [`LanguageCode`] could not be constructed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvalidLanguageCode {
    /// The input was empty.
    Empty,
    /// The input started with `-`, so a process could read it as an option.
    LeadingDash,
    /// The input contained whitespace or a control character.
    InvalidCharacter,
}

impl fmt::Display for InvalidLanguageCode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::Empty => "a language code cannot be empty",
            Self::LeadingDash => "a language code cannot start with a dash",
            Self::InvalidCharacter => {
                "a language code cannot contain whitespace or control characters"
            }
        };

        formatter.write_str(message)
    }
}

impl std::error::Error for InvalidLanguageCode {}

/// One language in the embedded table.
///
/// The English name is rendered; the native name is searchable only and is
/// never displayed (SPEC D61).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Language {
    code: LanguageCode,
    english_name: &'static str,
    native_name: Option<&'static str>,
}

impl Language {
    /// Returns the code passed verbatim to `trans`.
    pub fn code(&self) -> &LanguageCode {
        &self.code
    }

    /// Returns the English display name, such as `Portuguese (Brazilian)`.
    pub fn english_name(&self) -> &'static str {
        self.english_name
    }

    /// Returns the native name when the table carries one, for search only.
    pub fn native_name(&self) -> Option<&'static str> {
        self.native_name
    }

    /// Returns the display form used by the selector, such as
    /// `Portuguese (Brazilian) (pt-BR)`.
    pub fn display(&self) -> String {
        format!("{} ({})", self.english_name, self.code)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_keep_the_input_when_constructing_a_valid_code() {
        // Arrange
        let raw = "pt-BR";

        // Act
        let code = LanguageCode::parse(raw).expect("pt-BR is a valid code");

        // Assert
        assert_eq!(code.as_str(), raw);
    }

    #[test]
    fn should_reject_the_input_when_the_code_is_empty() {
        // Act
        let result = LanguageCode::parse("");

        // Assert
        assert_eq!(result, Err(InvalidLanguageCode::Empty));
    }

    #[test]
    fn should_reject_the_input_when_the_code_starts_with_a_dash() {
        // Act
        let result = LanguageCode::parse("--help");

        // Assert
        assert_eq!(result, Err(InvalidLanguageCode::LeadingDash));
    }

    #[test]
    fn should_deduplicate_codes_when_they_are_used_as_map_keys() {
        // Arrange
        let mut codes = std::collections::HashSet::new();

        // Act
        codes.insert(LanguageCode::parse("pt-BR").expect("pt-BR is valid"));
        codes.insert(LanguageCode::parse("pt-BR").expect("pt-BR is valid"));

        // Assert
        assert_eq!(codes.len(), 1);
    }

    #[test]
    fn should_reject_the_input_when_the_code_contains_whitespace() {
        // Act
        let result = LanguageCode::parse("pt BR");

        // Assert
        assert_eq!(result, Err(InvalidLanguageCode::InvalidCharacter));
    }

    #[test]
    fn should_reject_the_input_when_the_code_contains_a_control_character() {
        // Act
        let result = LanguageCode::parse("pt\u{7}BR");

        // Assert
        assert_eq!(result, Err(InvalidLanguageCode::InvalidCharacter));
    }

    #[test]
    fn should_compare_by_value_when_two_codes_share_the_text() {
        // Arrange
        let left = LanguageCode::try_from("en").expect("en is valid");
        let right = LanguageCode::parse("en").expect("en is valid");

        // Assert
        assert_eq!(left, right);
    }

    #[test]
    fn should_format_the_code_when_displayed() {
        // Arrange
        let code = LanguageCode::try_from("zh-CN").expect("zh-CN is valid");

        // Act
        let rendered = code.to_string();

        // Assert
        assert_eq!(rendered, "zh-CN");
    }

    #[test]
    fn should_report_159_languages_when_reading_the_table() {
        assert_eq!(all().len(), 159);
    }

    #[test]
    fn should_find_the_entry_when_the_code_matches_exactly() {
        // Act
        let found = find("pt-BR");

        // Assert
        assert_eq!(
            found.map(Language::english_name),
            Some("Portuguese (Brazilian)")
        );
    }

    #[test]
    fn should_return_none_when_the_code_differs_in_case() {
        assert!(find("pt-br").is_none());
    }

    #[test]
    fn should_return_every_language_when_the_needle_is_empty() {
        assert_eq!(search("").len(), 159);
    }

    #[test]
    fn should_match_ignoring_case_when_searching_an_english_name() {
        // Act
        let found = search("BRAZ");

        // Assert
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].code().as_str(), "pt-BR");
    }

    #[test]
    fn should_match_ignoring_diacritics_when_searching_an_english_name() {
        // Act
        let found = search("Queretaro");

        // Assert
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].code().as_str(), "otq");
    }

    #[test]
    fn should_match_the_code_when_searching_a_region_subtag() {
        // Act
        let found = search("zh-tw");

        // Assert
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].english_name(), "Chinese (Traditional)");
    }

    #[test]
    fn should_match_a_native_name_when_searching_it() {
        // Act
        let brazilian = search("Brasileiro");
        let japanese = search("日本語");

        // Assert
        assert_eq!(brazilian.len(), 1);
        assert_eq!(brazilian[0].code().as_str(), "pt-BR");
        assert_eq!(japanese.len(), 1);
        assert_eq!(japanese[0].code().as_str(), "ja");
    }

    #[test]
    fn should_return_no_entry_when_the_needle_matches_nothing() {
        assert!(search("klingonish").is_empty());
    }

    #[test]
    fn should_keep_table_order_when_searching_a_shared_prefix() {
        // Act
        let found = search("chinese");

        // Assert
        let codes: Vec<&str> = found
            .iter()
            .map(|language| language.code().as_str())
            .collect();
        assert_eq!(codes, ["lzh", "zh-CN", "zh-TW"]);
    }

    #[test]
    fn should_point_into_the_table_when_reading_the_defaults() {
        // Act
        let source = default_source();
        let target = default_target();

        // Assert
        assert_eq!(source.code().as_str(), "en");
        assert_eq!(target.code().as_str(), "pt-BR");
        assert!(all().iter().any(|language| std::ptr::eq(language, source)));
        assert!(all().iter().any(|language| std::ptr::eq(language, target)));
    }

    #[test]
    fn should_render_name_then_code_when_displaying_a_language() {
        // Arrange
        let language = find("pt-BR").expect("pt-BR is in the table");

        // Act
        let rendered = language.display();

        // Assert
        assert_eq!(rendered, "Portuguese (Brazilian) (pt-BR)");
    }
}
