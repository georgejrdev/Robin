//! Translation through `translate-shell`.
//!
//! Robin never speaks to a provider itself: the adapter runs the local `trans`
//! binary with a fixed argv and the text on standard input (D34). The result is
//! sanitised here because it is external text (D43), and every failure becomes
//! a named state instead of a crash or a hang (R15, R22).

use std::fmt;

use crate::language::LanguageCode;
use crate::sanitize::external_text;

/// One translation request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TranslationRequest {
    text: String,
    source: LanguageCode,
    target: LanguageCode,
}

impl TranslationRequest {
    /// Builds a request from the input text and the selected pair.
    pub fn new(text: impl Into<String>, source: LanguageCode, target: LanguageCode) -> Self {
        Self {
            text: text.into(),
            source,
            target,
        }
    }

    /// Returns the text to translate.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Returns the selected source code.
    pub fn source(&self) -> &LanguageCode {
        &self.source
    }

    /// Returns the selected target code.
    pub fn target(&self) -> &LanguageCode {
        &self.target
    }
}

/// A successful translation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Translation {
    text: String,
}

impl Translation {
    /// Builds a translation, stripping control characters from the output.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: external_text(&text.into()),
        }
    }

    /// Returns the translated text.
    pub fn text(&self) -> &str {
        &self.text
    }
}

/// Why a translation failed, with a cause and a next action (R15, R22).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TranslateError {
    /// The input was empty after trimming.
    EmptyInput,
    /// `trans` is not installed or not on `PATH`.
    MissingDependency,
    /// The engine refused the request because of rate limiting.
    RateLimited {
        /// The engine's message, sanitised and shortened.
        detail: String,
    },
    /// `trans` did not finish within the bounded timeout.
    Timeout,
    /// `trans` produced no usable text.
    EmptyOutput,
    /// Any other failure reported by `trans`.
    Failed {
        /// The tool's message, sanitised and shortened.
        detail: String,
    },
}

impl fmt::Display for TranslateError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyInput => formatter.write_str("there is no text to translate"),
            Self::MissingDependency => formatter
                .write_str("translate-shell (`trans`) is not installed; install it and retry"),
            Self::RateLimited { detail } => write!(
                formatter,
                "the translation engine is rate limiting ({detail}); choose another engine in config.toml and retry"
            ),
            Self::Timeout => {
                formatter.write_str("trans did not answer in time; check the network and retry")
            }
            Self::EmptyOutput => formatter
                .write_str("trans returned no text; try another engine or another language pair"),
            Self::Failed { detail } => write!(formatter, "trans failed: {detail}"),
        }
    }
}

impl std::error::Error for TranslateError {}

/// Translates text through the local engine.
pub trait Translator: Send + Sync {
    /// Translates one request, returning a named error on failure.
    fn translate(&self, request: &TranslationRequest) -> Result<Translation, TranslateError>;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language;

    fn request() -> TranslationRequest {
        TranslationRequest::new(
            "hello",
            language::find("en").expect("en exists").code().clone(),
            language::find("pt-BR")
                .expect("pt-BR exists")
                .code()
                .clone(),
        )
    }

    #[test]
    fn should_keep_the_pair_when_building_a_request() {
        // Act
        let request = request();

        // Assert
        assert_eq!(request.source().as_str(), "en");
        assert_eq!(request.target().as_str(), "pt-BR");
        assert_eq!(request.text(), "hello");
    }

    #[test]
    fn should_strip_control_characters_when_building_a_translation() {
        // Act
        let translation = Translation::new("\u{1b}]0;pwned\u{7}olá\n");

        // Assert
        assert_eq!(translation.text(), "]0;pwnedolá\n");
    }

    #[test]
    fn should_name_translate_shell_when_the_dependency_is_missing() {
        // Act
        let message = TranslateError::MissingDependency.to_string();

        // Assert
        assert!(message.contains("translate-shell"));
    }

    #[test]
    fn should_offer_a_next_action_when_the_engine_is_rate_limited() {
        // Act
        let message = TranslateError::RateLimited {
            detail: "slow down".to_owned(),
        }
        .to_string();

        // Assert
        assert!(message.contains("another engine"));
    }
}
