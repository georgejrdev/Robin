//! TOML configuration at `$XDG_CONFIG_HOME/robin/config.toml` (D27).
//!
//! The file is optional: a missing file yields the defaults silently. Unknown
//! top-level keys, unknown language codes, wrong value types, and malformed
//! TOML all produce warnings and leave a usable configuration (D55, D63).
//!
//! Recognised keys:
//!
//! ```toml
//! version = 1
//! engine = "google"
//! source_language = "en"
//! target_language = "pt-BR"
//! watch_root = "/absolute/path"
//! timeout_seconds = 10
//! ```

use std::env;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use robin_core::config::{Config, ConfigSource, ConfigWarning, LoadedConfig};
use robin_core::sanitize::external_text;
use toml::Value;

/// Reads the configuration from a TOML file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigFile {
    path: PathBuf,
}

impl ConfigFile {
    /// Creates a reader for an explicit path.
    pub fn at(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// Returns the default path, `$XDG_CONFIG_HOME/robin/config.toml`, falling
    /// back to `$HOME/.config/robin/config.toml`.
    ///
    /// Returns `None` when neither variable is set.
    pub fn default_path() -> Option<PathBuf> {
        let base = env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| env::var_os("HOME").map(|home| Path::new(&home).join(".config")))?;

        Some(base.join("robin").join("config.toml"))
    }

    /// Returns the path this reader uses.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Reads and validates the file.
    pub fn read(&self) -> LoadedConfig {
        let mut config = Config::new();
        let mut warnings = Vec::new();
        let loaded = |config: Config, warnings: Vec<ConfigWarning>, found: bool| LoadedConfig {
            config,
            warnings,
            path: self.path.clone(),
            found,
        };

        let raw = match fs::read_to_string(&self.path) {
            Ok(raw) => raw,
            Err(error) if error.kind() == ErrorKind::NotFound => {
                return loaded(config, warnings, false);
            }
            Err(error) => {
                warnings.push(ConfigWarning::Malformed {
                    message: external_text(&error.to_string()),
                });
                return loaded(config, warnings, true);
            }
        };

        let value: Value = match toml::from_str(&raw) {
            Ok(value) => value,
            Err(error) => {
                warnings.push(ConfigWarning::Malformed {
                    message: external_text(&error.to_string()),
                });
                return loaded(config, warnings, true);
            }
        };

        let Some(table) = value.as_table() else {
            warnings.push(ConfigWarning::Malformed {
                message: "the document must be a table".to_owned(),
            });
            return loaded(config, warnings, true);
        };

        if let Some(version) = table.get("version")
            && version.as_integer() != Some(1)
        {
            warnings.push(ConfigWarning::UnsupportedVersion {
                found: external_text(&version.to_string()),
            });
        }

        for (key, value) in table {
            match key.as_str() {
                "version" => {}
                "engine" => {
                    if let Some(raw) = string_value(value, "engine", &mut warnings) {
                        push_warning(config.apply_engine(&raw), &mut warnings);
                    }
                }
                "source_language" => {
                    if let Some(raw) = string_value(value, "source_language", &mut warnings) {
                        push_warning(config.apply_source_language(&raw), &mut warnings);
                    }
                }
                "target_language" => {
                    if let Some(raw) = string_value(value, "target_language", &mut warnings) {
                        push_warning(config.apply_target_language(&raw), &mut warnings);
                    }
                }
                "watch_root" => {
                    if let Some(raw) = string_value(value, "watch_root", &mut warnings) {
                        push_warning(config.apply_watch_root(&raw), &mut warnings);
                    }
                }
                "timeout_seconds" => match value.as_integer() {
                    Some(seconds) => {
                        push_warning(config.apply_timeout_seconds(seconds), &mut warnings);
                    }
                    None => warnings.push(ConfigWarning::InvalidValue {
                        key: "timeout_seconds",
                        reason: "expected a whole number of seconds".to_owned(),
                    }),
                },
                other => warnings.push(ConfigWarning::UnknownKey {
                    key: external_text(other),
                }),
            }
        }

        loaded(config, warnings, true)
    }
}

impl ConfigSource for ConfigFile {
    fn load(&self) -> LoadedConfig {
        self.read()
    }
}

fn string_value(
    value: &Value,
    key: &'static str,
    warnings: &mut Vec<ConfigWarning>,
) -> Option<String> {
    let Some(raw) = value.as_str() else {
        warnings.push(ConfigWarning::InvalidValue {
            key,
            reason: "expected a string".to_owned(),
        });
        return None;
    };

    Some(external_text(raw))
}

fn push_warning(warning: Option<ConfigWarning>, warnings: &mut Vec<ConfigWarning>) {
    if let Some(warning) = warning {
        warnings.push(warning);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use robin_core::config::{DEFAULT_TIMEOUT, LanguageSlot};
    use std::time::Duration;
    use tempfile::TempDir;

    fn write(contents: &str) -> (TempDir, ConfigFile) {
        let directory = tempfile::tempdir().expect("a temporary directory");
        let path = directory.path().join("config.toml");
        fs::write(&path, contents).expect("the fixture is writable");
        let file = ConfigFile::at(&path);
        (directory, file)
    }

    #[test]
    fn should_return_the_defaults_when_the_file_is_missing() {
        // Arrange
        let directory = tempfile::tempdir().expect("a temporary directory");
        let file = ConfigFile::at(directory.path().join("missing.toml"));

        // Act
        let loaded = file.read();

        // Assert
        assert!(!loaded.found);
        assert!(loaded.warnings.is_empty());
        assert_eq!(loaded.config, Config::new());
    }

    #[test]
    fn should_apply_every_known_key_when_the_file_is_valid() {
        // Arrange
        let (_directory, file) = write(
            r#"
version = 1
engine = "bing"
source_language = "ja"
target_language = "pt-PT"
watch_root = "/tmp/project"
timeout_seconds = 30
"#,
        );

        // Act
        let loaded = file.read();

        // Assert
        assert!(loaded.found);
        assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
        assert_eq!(loaded.config.engine().as_str(), "bing");
        assert_eq!(loaded.config.source().as_str(), "ja");
        assert_eq!(loaded.config.target().as_str(), "pt-PT");
        assert_eq!(loaded.config.watch_root(), Some(Path::new("/tmp/project")));
        assert_eq!(loaded.config.timeout(), Duration::from_secs(30));
    }

    #[test]
    fn should_fall_back_when_the_target_code_is_unknown() {
        // Arrange
        let (_directory, file) = write("target_language = \"xx\"\n");

        // Act
        let loaded = file.read();

        // Assert
        assert_eq!(loaded.config.target().as_str(), "pt-BR");
        assert!(loaded.warnings.iter().any(|warning| matches!(
            warning,
            ConfigWarning::UnknownLanguage {
                slot: LanguageSlot::Target,
                ..
            }
        )));
    }

    #[test]
    fn should_keep_the_known_values_when_a_key_is_unknown() {
        // Arrange
        let (_directory, file) = write("engine = \"bing\"\nfuture_key = true\n");

        // Act
        let loaded = file.read();

        // Assert
        assert_eq!(loaded.config.engine().as_str(), "bing");
        assert!(loaded.warnings.iter().any(|warning| matches!(
            warning,
            ConfigWarning::UnknownKey { key } if key == "future_key"
        )));
    }

    #[test]
    fn should_use_the_defaults_when_the_file_is_malformed() {
        // Arrange
        let (_directory, file) = write("engine = [unterminated\n");

        // Act
        let loaded = file.read();

        // Assert
        assert_eq!(loaded.config, Config::new());
        assert!(
            loaded
                .warnings
                .iter()
                .any(|warning| matches!(warning, ConfigWarning::Malformed { .. }))
        );
    }

    #[test]
    fn should_keep_the_default_engine_when_the_name_is_not_safe() {
        // Arrange
        let (_directory, file) = write("engine = \"--help\"\n");

        // Act
        let loaded = file.read();

        // Assert
        assert_eq!(loaded.config.engine().as_str(), "google");
        assert!(
            loaded.warnings.iter().any(|warning| matches!(
                warning,
                ConfigWarning::InvalidValue { key: "engine", .. }
            ))
        );
    }

    #[test]
    fn should_store_the_watch_root_when_it_is_relative() {
        // Arrange
        let (_directory, file) = write("watch_root = \"project\"\n");

        // Act
        let loaded = file.read();

        // Assert
        assert_eq!(loaded.config.watch_root(), Some(Path::new("project")));
        assert!(!loaded.warnings.iter().any(|warning| matches!(
            warning,
            ConfigWarning::InvalidValue {
                key: "watch_root",
                ..
            }
        )));
    }

    #[test]
    fn should_keep_the_default_timeout_when_the_value_is_zero() {
        // Arrange
        let (_directory, file) = write("timeout_seconds = 0\n");

        // Act
        let loaded = file.read();

        // Assert
        assert_eq!(loaded.config.timeout(), DEFAULT_TIMEOUT);
        assert!(loaded.warnings.iter().any(|warning| matches!(
            warning,
            ConfigWarning::InvalidValue {
                key: "timeout_seconds",
                ..
            }
        )));
    }

    #[test]
    fn should_warn_when_the_version_is_not_one() {
        // Arrange
        let (_directory, file) = write("version = 2\n");

        // Act
        let loaded = file.read();

        // Assert
        assert!(
            loaded
                .warnings
                .iter()
                .any(|warning| matches!(warning, ConfigWarning::UnsupportedVersion { .. }))
        );
    }

    #[test]
    fn should_sanitize_the_unknown_key_when_it_carries_a_control_character() {
        // Arrange
        let (_directory, file) = write("\"bad\\u001Bkey\" = 1\n");

        // Act
        let loaded = file.read();

        // Assert
        assert!(loaded.warnings.iter().any(|warning| matches!(
            warning,
            ConfigWarning::UnknownKey { key } if key == "badkey"
        )));
    }

    #[test]
    fn should_resolve_the_default_path_when_the_environment_is_set() {
        // The test reads the process environment, so it only asserts the shape
        // of the suffix rather than a concrete value.
        if let Some(path) = ConfigFile::default_path() {
            assert!(path.ends_with("robin/config.toml"));
        }
    }
}
