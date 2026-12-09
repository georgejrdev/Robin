//! User configuration: the translation engine, the language pair, the watched
//! root, and the translation timeout.
//!
//! The file is read once at startup (D55), and every invalid value produces a
//! warning instead of a failed launch (D63). The composition root decides the
//! precedence between command-line arguments, environment, file, and defaults
//! (D27); this module only validates and stores.

use std::fmt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::language::{self, LanguageCode};

/// The engine passed to `trans` through `-engine`.
///
/// The name is deliberately free-form: `trans` accepts several engines beyond
/// the default, so the adapter passes the validated name through verbatim.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Engine(String);

impl Engine {
    /// Returns the engine `trans` uses when the user has not chosen one.
    pub fn google() -> Self {
        Self("google".to_owned())
    }

    /// Parses an engine name, rejecting values that could be read as an option
    /// or that cannot be passed as a single argv element.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidEngine`] when the name is empty, starts with `-`, or
    /// contains whitespace or a control character.
    pub fn parse(raw: &str) -> Result<Self, InvalidEngine> {
        if raw.is_empty() {
            return Err(InvalidEngine::Empty);
        }
        if raw.starts_with('-') {
            return Err(InvalidEngine::LeadingDash);
        }
        if raw
            .chars()
            .any(|character| character.is_whitespace() || character.is_control())
        {
            return Err(InvalidEngine::InvalidCharacter);
        }

        Ok(Self(raw.to_owned()))
    }

    /// Returns the engine name exactly as `trans` expects it.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Default for Engine {
    fn default() -> Self {
        Self::google()
    }
}

impl fmt::Display for Engine {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// Why an [`Engine`] could not be constructed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvalidEngine {
    /// The name was empty.
    Empty,
    /// The name started with `-` and could be read as an option.
    LeadingDash,
    /// The name contained whitespace or a control character.
    InvalidCharacter,
}

impl fmt::Display for InvalidEngine {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::Empty => "an engine name cannot be empty",
            Self::LeadingDash => "an engine name cannot start with a dash",
            Self::InvalidCharacter => {
                "an engine name cannot contain whitespace or control characters"
            }
        };

        formatter.write_str(message)
    }
}

impl std::error::Error for InvalidEngine {}

/// The language slot a configuration value applies to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LanguageSlot {
    /// The source language (`source_language`).
    Source,
    /// The target language (`target_language`).
    Target,
}

impl LanguageSlot {
    /// Returns the configuration key that carries this slot.
    pub fn key(self) -> &'static str {
        match self {
            Self::Source => "source_language",
            Self::Target => "target_language",
        }
    }
}

/// A value that was rejected or normalised while reading configuration.
///
/// Warnings are shown at startup and never stop Robin from launching (D63).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigWarning {
    /// A top-level key Robin does not know.
    UnknownKey {
        /// The unknown key, sanitised for display.
        key: String,
    },
    /// A `version` other than the supported one.
    UnsupportedVersion {
        /// The value found in the file.
        found: String,
    },
    /// A language code that is not in the embedded table.
    UnknownLanguage {
        /// Which selector the code belongs to.
        slot: LanguageSlot,
        /// The rejected value.
        value: String,
        /// The code that took its place.
        fallback: LanguageCode,
    },
    /// A known key with a value of the wrong shape or type.
    InvalidValue {
        /// The configuration key.
        key: &'static str,
        /// A short reason, sanitised for display.
        reason: String,
    },
    /// The file could not be parsed as TOML.
    Malformed {
        /// The parser's message, sanitised for display.
        message: String,
    },
}

impl fmt::Display for ConfigWarning {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownKey { key } => {
                write!(formatter, "unknown configuration key `{key}`; ignored")
            }
            Self::UnsupportedVersion { found } => {
                write!(
                    formatter,
                    "unsupported configuration version `{found}`; expected 1"
                )
            }
            Self::UnknownLanguage {
                slot,
                value,
                fallback,
            } => write!(
                formatter,
                "unknown {} `{value}`; falling back to {fallback}",
                slot.key()
            ),
            Self::InvalidValue { key, reason } => {
                write!(
                    formatter,
                    "invalid value for `{key}`: {reason}; using the default"
                )
            }
            Self::Malformed { message } => {
                write!(
                    formatter,
                    "configuration is not valid TOML: {message}; using defaults"
                )
            }
        }
    }
}

/// The default translation timeout: ten seconds (D34).
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(10);

/// The largest timeout a configuration may request, in seconds.
pub const MAX_TIMEOUT_SECONDS: u64 = 600;

/// Validated configuration.
///
/// Construction starts from the defaults; each `apply_*` method either accepts
/// the value or leaves the previous one in place and returns a warning.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    engine: Engine,
    source: LanguageCode,
    target: LanguageCode,
    watch_root: Option<PathBuf>,
    timeout: Duration,
}

impl Default for Config {
    fn default() -> Self {
        Self::new()
    }
}

impl Config {
    /// Returns the defaults: engine `google`, `en` → `pt-BR`, no watched-root
    /// override, and a ten-second translation timeout.
    pub fn new() -> Self {
        Self {
            engine: Engine::default(),
            source: language::default_source().code().clone(),
            target: language::default_target().code().clone(),
            watch_root: None,
            timeout: DEFAULT_TIMEOUT,
        }
    }

    /// Returns the translation engine.
    pub fn engine(&self) -> &Engine {
        &self.engine
    }

    /// Returns the source language code.
    pub fn source(&self) -> &LanguageCode {
        &self.source
    }

    /// Returns the target language code.
    pub fn target(&self) -> &LanguageCode {
        &self.target
    }

    /// Returns the configured watched root, when the user set one.
    pub fn watch_root(&self) -> Option<&Path> {
        self.watch_root.as_deref()
    }

    /// Returns the bounded translation timeout.
    pub fn timeout(&self) -> Duration {
        self.timeout
    }

    /// Applies an engine name.
    ///
    /// Returns a warning and keeps the previous engine when the name is
    /// rejected.
    pub fn apply_engine(&mut self, raw: &str) -> Option<ConfigWarning> {
        match Engine::parse(raw) {
            Ok(engine) => {
                self.engine = engine;
                None
            }
            Err(error) => Some(ConfigWarning::InvalidValue {
                key: "engine",
                reason: error.to_string(),
            }),
        }
    }

    /// Applies a source language code.
    ///
    /// An unknown code falls back to the default source and produces a warning
    /// (D63).
    pub fn apply_source_language(&mut self, raw: &str) -> Option<ConfigWarning> {
        self.apply_language(LanguageSlot::Source, raw)
    }

    /// Applies a target language code.
    ///
    /// An unknown code falls back to the default target and produces a warning
    /// (D63).
    pub fn apply_target_language(&mut self, raw: &str) -> Option<ConfigWarning> {
        self.apply_language(LanguageSlot::Target, raw)
    }

    /// Applies a watched root, absolute or relative to the repository root.
    ///
    /// The value is stored as written; the composition root resolves a relative
    /// path against the repository root and expands a leading `~` (D81). Only an
    /// empty or whitespace-only value is rejected (D38).
    pub fn apply_watch_root(&mut self, raw: &str) -> Option<ConfigWarning> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Some(ConfigWarning::InvalidValue {
                key: "watch_root",
                reason: "the path cannot be empty".to_owned(),
            });
        }

        self.watch_root = Some(PathBuf::from(trimmed));
        None
    }

    /// Applies a timeout in whole seconds, bounded to `1..=MAX_TIMEOUT_SECONDS`.
    pub fn apply_timeout_seconds(&mut self, seconds: i64) -> Option<ConfigWarning> {
        let valid = u64::try_from(seconds)
            .ok()
            .filter(|seconds| (1..=MAX_TIMEOUT_SECONDS).contains(seconds));
        let Some(seconds) = valid else {
            return Some(ConfigWarning::InvalidValue {
                key: "timeout_seconds",
                reason: format!("expected a whole number between 1 and {MAX_TIMEOUT_SECONDS}"),
            });
        };

        self.timeout = Duration::from_secs(seconds);
        None
    }

    fn apply_language(&mut self, slot: LanguageSlot, raw: &str) -> Option<ConfigWarning> {
        if let Some(code) = resolve_code(raw) {
            self.set_language(slot, code);
            return None;
        }

        let fallback = match slot {
            LanguageSlot::Source => language::default_source(),
            LanguageSlot::Target => language::default_target(),
        };
        let code = fallback.code().clone();
        self.set_language(slot, code.clone());

        Some(ConfigWarning::UnknownLanguage {
            slot,
            value: raw.to_owned(),
            fallback: code,
        })
    }

    fn set_language(&mut self, slot: LanguageSlot, code: LanguageCode) {
        match slot {
            LanguageSlot::Source => self.source = code,
            LanguageSlot::Target => self.target = code,
        }
    }
}

/// Resolves a configured code to a value `trans` accepts.
///
/// The table is the authority for the selector (D67), but configuration also
/// accepts a bare primary subtag such as `pt` when the table carries a regional
/// variant (`pt-BR`, `pt-PT`). A code with no variant in the table, such as
/// `xx`, is still unknown and falls back with a warning (D63, AC-28).
fn resolve_code(raw: &str) -> Option<LanguageCode> {
    if let Some(language) = language::find(raw) {
        return Some(language.code().clone());
    }

    let code = LanguageCode::parse(raw).ok()?;
    if raw.contains('-') {
        return None;
    }

    let matches_variant = language::all().iter().any(|language| {
        language
            .code()
            .as_str()
            .split('-')
            .next()
            .is_some_and(|primary| primary.eq_ignore_ascii_case(raw))
    });

    matches_variant.then_some(code)
}

/// Expands a leading `~` in `raw` using `home`.
///
/// Only the exact forms `~` and `~/…` are recognised; any other tilde form is
/// left untouched. When no home directory is known the path is returned as
/// written (D81).
pub fn expand_home(raw: &str, home: Option<&Path>) -> PathBuf {
    let trimmed = raw.trim();
    let Some(home) = home else {
        return PathBuf::from(trimmed);
    };

    if trimmed == "~" {
        return home.to_path_buf();
    }
    if let Some(rest) = trimmed.strip_prefix("~/") {
        return home.join(rest);
    }

    PathBuf::from(trimmed)
}

/// Resolves a watched path against `base`, expanding a leading `~`.
///
/// An absolute path is kept; a relative path is joined to `base`. The result is
/// not canonicalised, so a path that does not exist yet still resolves (D81).
pub fn resolve_watch_path(raw: &str, base: &Path, home: Option<&Path>) -> PathBuf {
    if raw.trim().is_empty() {
        return base.to_path_buf();
    }

    let expanded = expand_home(raw, home);
    if expanded.is_absolute() {
        return expanded;
    }

    base.join(expanded)
}

/// The result of reading a configuration file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadedConfig {
    /// The validated configuration, always usable.
    pub config: Config,
    /// Everything that was ignored or normalised.
    pub warnings: Vec<ConfigWarning>,
    /// The path that was read, whether or not it existed.
    pub path: PathBuf,
    /// Whether the file existed.
    pub found: bool,
}

/// A source of configuration.
pub trait ConfigSource {
    /// Reads and validates the configuration once.
    fn load(&self) -> LoadedConfig;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_return_the_defaults_when_nothing_is_applied() {
        // Act
        let config = Config::new();

        // Assert
        assert_eq!(config.engine().as_str(), "google");
        assert_eq!(config.source().as_str(), "en");
        assert_eq!(config.target().as_str(), "pt-BR");
        assert!(config.watch_root().is_none());
        assert_eq!(config.timeout(), DEFAULT_TIMEOUT);
    }

    #[test]
    fn should_store_the_engine_when_the_name_is_valid() {
        // Arrange
        let mut config = Config::new();

        // Act
        let warning = config.apply_engine("bing");

        // Assert
        assert!(warning.is_none());
        assert_eq!(config.engine().as_str(), "bing");
    }

    #[test]
    fn should_keep_the_default_engine_when_the_name_starts_with_a_dash() {
        // Arrange
        let mut config = Config::new();

        // Act
        let warning = config.apply_engine("--help");

        // Assert
        assert!(warning.is_some());
        assert_eq!(config.engine().as_str(), "google");
    }

    #[test]
    fn should_store_the_pair_when_both_codes_are_in_the_table() {
        // Arrange
        let mut config = Config::new();

        // Act
        let source_warning = config.apply_source_language("ja");
        let target_warning = config.apply_target_language("pt-PT");

        // Assert
        assert!(source_warning.is_none());
        assert!(target_warning.is_none());
        assert_eq!(config.source().as_str(), "ja");
        assert_eq!(config.target().as_str(), "pt-PT");
    }

    #[test]
    fn should_fall_back_to_the_default_when_the_target_code_is_unknown() {
        // Arrange
        let mut config = Config::new();

        // Act
        let warning = config.apply_target_language("xx");

        // Assert
        assert_eq!(config.target().as_str(), "pt-BR");
        assert!(matches!(
            warning,
            Some(ConfigWarning::UnknownLanguage {
                slot: LanguageSlot::Target,
                fallback,
                ..
            }) if fallback.as_str() == "pt-BR"
        ));
    }

    #[test]
    fn should_accept_a_bare_primary_subtag_when_the_table_has_a_variant() {
        // Arrange
        let mut config = Config::new();

        // Act: `pt` is an alias `trans` accepts although the table lists only
        // `pt-BR` and `pt-PT` (D67).
        let warning = config.apply_target_language("pt");

        // Assert
        assert!(warning.is_none());
        assert_eq!(config.target().as_str(), "pt");
    }

    #[test]
    fn should_reject_a_bare_subtag_when_the_table_has_no_variant() {
        // Arrange
        let mut config = Config::new();

        // Act: `xx` looks like an alias but no table code starts with it.
        let warning = config.apply_target_language("xx");

        // Assert
        assert!(warning.is_some());
        assert_eq!(config.target().as_str(), "pt-BR");
    }

    #[test]
    fn should_store_the_root_when_the_path_is_absolute() {
        // Arrange
        let mut config = Config::new();

        // Act
        let warning = config.apply_watch_root("/tmp/project");

        // Assert
        assert!(warning.is_none());
        assert_eq!(config.watch_root(), Some(Path::new("/tmp/project")));
    }

    #[test]
    fn should_store_the_root_when_the_path_is_relative() {
        // Arrange
        let mut config = Config::new();

        // Act
        let warning = config.apply_watch_root("project");

        // Assert
        assert!(warning.is_none());
        assert_eq!(config.watch_root(), Some(Path::new("project")));
    }

    #[test]
    fn should_reject_the_root_when_the_path_is_empty() {
        // Arrange
        let mut config = Config::new();

        // Act
        let warning = config.apply_watch_root("   ");

        // Assert
        assert!(matches!(
            warning,
            Some(ConfigWarning::InvalidValue {
                key: "watch_root",
                ..
            })
        ));
        assert!(config.watch_root().is_none());
    }

    #[test]
    fn should_join_a_relative_watch_path_to_the_base() {
        // Act
        let path = resolve_watch_path("subdir", Path::new("/repo"), None);

        // Assert
        assert_eq!(path, PathBuf::from("/repo/subdir"));
    }

    #[test]
    fn should_keep_a_parent_component_when_joining_a_relative_watch_path() {
        // Act
        let path = resolve_watch_path("../sibling", Path::new("/repo"), None);

        // Assert: the join is lexical; the operating system resolves `..`.
        assert_eq!(path, PathBuf::from("/repo/../sibling"));
    }

    #[test]
    fn should_keep_an_absolute_watch_path() {
        // Act
        let path = resolve_watch_path("/var/log", Path::new("/repo"), None);

        // Assert
        assert_eq!(path, PathBuf::from("/var/log"));
    }

    #[test]
    fn should_expand_a_leading_tilde_to_the_home_directory() {
        // Act
        let path = resolve_watch_path("~/logs", Path::new("/repo"), Some(Path::new("/home/user")));

        // Assert
        assert_eq!(path, PathBuf::from("/home/user/logs"));
    }

    #[test]
    fn should_expand_a_bare_tilde_to_the_home_directory() {
        // Act
        let path = resolve_watch_path("~", Path::new("/repo"), Some(Path::new("/home/user")));

        // Assert
        assert_eq!(path, PathBuf::from("/home/user"));
    }

    #[test]
    fn should_leave_the_tilde_relative_when_no_home_is_known() {
        // Act
        let path = resolve_watch_path("~/logs", Path::new("/repo"), None);

        // Assert
        assert_eq!(path, PathBuf::from("/repo/~/logs"));
    }

    #[test]
    fn should_store_the_timeout_when_it_is_within_the_bounds() {
        // Arrange
        let mut config = Config::new();

        // Act
        let warning = config.apply_timeout_seconds(30);

        // Assert
        assert!(warning.is_none());
        assert_eq!(config.timeout(), Duration::from_secs(30));
    }

    #[test]
    fn should_keep_the_default_timeout_when_it_is_zero() {
        // Arrange
        let mut config = Config::new();

        // Act
        let warning = config.apply_timeout_seconds(0);

        // Assert
        assert!(warning.is_some());
        assert_eq!(config.timeout(), DEFAULT_TIMEOUT);
    }
}
