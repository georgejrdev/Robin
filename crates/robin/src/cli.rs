//! The command line, the environment, and configuration precedence.
//!
//! Precedence is CLI > environment > file > default (SPEC D27). Every rejected
//! value warns and leaves the previous one in place (D63), except a malformed
//! command line, which is a usage error and exits 2 (D50).

use std::env;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use robin_core::config::{Config, ConfigWarning, Engine, LoadedConfig};

/// The text printed by `--help`.
pub const USAGE: &str = "\
robin — a terminal workbench over a repository

Usage:
  robin [PATH] [OPTIONS]

Arguments:
  PATH                 Start directory (default: the current directory)

Options:
  --config <FILE>      Read configuration from FILE
  --watch <DIR>        Watch DIR (absolute, or relative to the repository root)
  --engine <NAME>      Override the translation engine
  --diagnostics        Print environment facts and exit
  -h, --help           Print this help and exit
  -V, --version        Print the version and exit

Keys:
  q quit · 1-5 focus · Tab cycle · d diff · a action · Ctrl-C quit
";

/// Parsed command-line arguments.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Cli {
    /// The starting directory.
    pub path: Option<PathBuf>,
    /// The configuration file to read.
    pub config: Option<PathBuf>,
    /// The folder to watch, absolute or relative to the repository root,
    /// overriding the file and the environment.
    pub watch: Option<PathBuf>,
    /// The translation engine, overriding the file and the environment.
    pub engine: Option<Engine>,
    /// Whether to print environment facts and exit.
    pub diagnostics: bool,
    /// Whether to print help and exit.
    pub help: bool,
    /// Whether to print the version and exit.
    pub version: bool,
}

impl Cli {
    /// Parses arguments without the program name.
    ///
    /// # Errors
    ///
    /// Returns [`UsageError`] for an unknown option, a missing value, more than
    /// one positional path, or an invalid engine name.
    pub fn parse<I>(args: I) -> Result<Self, UsageError>
    where
        I: IntoIterator<Item = OsString>,
    {
        let mut cli = Self::default();
        let mut positional: Option<PathBuf> = None;
        let mut args = args.into_iter();
        let mut literal = false;

        while let Some(argument) = args.next() {
            if !literal && argument == "--" {
                literal = true;
                continue;
            }

            let option = if literal {
                None
            } else {
                argument
                    .to_str()
                    .filter(|text| text.starts_with('-') && *text != "-")
            };

            if let Some(option) = option {
                match option {
                    "-h" | "--help" => cli.help = true,
                    "-V" | "--version" => cli.version = true,
                    "--diagnostics" => cli.diagnostics = true,
                    "--config" | "--watch" | "--engine" => {
                        let value = args
                            .next()
                            .ok_or_else(|| UsageError::MissingValue(option.to_owned()))?;
                        apply_value(&mut cli, option, value)?;
                    }
                    _ => {
                        if let Some(value) = option.strip_prefix("--config=") {
                            cli.config = Some(PathBuf::from(value));
                        } else if let Some(value) = option.strip_prefix("--watch=") {
                            cli.watch = Some(PathBuf::from(value));
                        } else if let Some(value) = option.strip_prefix("--engine=") {
                            cli.engine = Some(parse_engine(value)?);
                        } else {
                            return Err(UsageError::UnknownOption(option.to_owned()));
                        }
                    }
                }
                continue;
            }

            if positional.is_some() {
                return Err(UsageError::TooManyPaths);
            }
            positional = Some(PathBuf::from(argument));
        }

        cli.path = positional;
        Ok(cli)
    }
}

fn apply_value(cli: &mut Cli, option: &str, value: OsString) -> Result<(), UsageError> {
    match option {
        "--config" => cli.config = Some(PathBuf::from(value)),
        "--watch" => cli.watch = Some(PathBuf::from(value)),
        "--engine" => {
            let text = value.to_str().ok_or_else(|| {
                UsageError::InvalidEngine("the name is not valid UTF-8".to_owned())
            })?;
            cli.engine = Some(parse_engine(text)?);
        }
        _ => {}
    }

    Ok(())
}

fn parse_engine(raw: &str) -> Result<Engine, UsageError> {
    Engine::parse(raw).map_err(|error| UsageError::InvalidEngine(error.to_string()))
}

/// Why the command line was rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UsageError {
    /// An option that needs a value was the last argument.
    MissingValue(String),
    /// An option Robin does not know.
    UnknownOption(String),
    /// More than one positional path.
    TooManyPaths,
    /// `--engine` carried a name `trans` could read as an option.
    InvalidEngine(String),
}

impl std::fmt::Display for UsageError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MissingValue(option) => write!(formatter, "`{option}` needs a value"),
            Self::UnknownOption(option) => write!(formatter, "unknown option `{option}`"),
            Self::TooManyPaths => formatter.write_str("only one starting path is accepted"),
            Self::InvalidEngine(reason) => write!(formatter, "invalid engine: {reason}"),
        }
    }
}

impl std::error::Error for UsageError {}

/// Configuration read from the environment.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EnvConfig {
    /// The engine override.
    pub engine: Option<String>,
    /// The source language override.
    pub source: Option<String>,
    /// The target language override.
    pub target: Option<String>,
    /// The watched-root override, absolute or relative to the repository root.
    pub watch_root: Option<String>,
    /// The translation timeout override, in whole seconds.
    pub timeout_seconds: Option<String>,
}

impl EnvConfig {
    /// Reads the `ROBIN_*` variables once.
    pub fn from_env() -> Self {
        Self {
            engine: env::var("ROBIN_ENGINE").ok(),
            source: env::var("ROBIN_SOURCE_LANGUAGE").ok(),
            target: env::var("ROBIN_TARGET_LANGUAGE").ok(),
            watch_root: env::var("ROBIN_WATCH_ROOT").ok(),
            timeout_seconds: env::var("ROBIN_TIMEOUT_SECONDS").ok(),
        }
    }
}

/// Applies the environment and the command line over the file configuration.
///
/// `cli_watch` is the already-resolved watch root: the composition root makes a
/// relative `--watch` absolute against the repository root before calling this
/// function (D81).
pub fn resolve(
    loaded: LoadedConfig,
    environment: &EnvConfig,
    cli: &Cli,
    cli_watch: Option<&Path>,
) -> (Config, Vec<String>) {
    let mut config = loaded.config;
    let mut warnings: Vec<String> = loaded.warnings.iter().map(ToString::to_string).collect();

    apply_environment(&mut config, environment, &mut warnings);

    if let Some(engine) = &cli.engine {
        push(config.apply_engine(engine.as_str()), &mut warnings);
    }
    if let Some(root) = cli_watch
        && let Some(text) = root.to_str()
    {
        push(config.apply_watch_root(text), &mut warnings);
    }

    (config, warnings)
}

fn apply_environment(config: &mut Config, environment: &EnvConfig, warnings: &mut Vec<String>) {
    if let Some(raw) = &environment.engine {
        push(config.apply_engine(raw), warnings);
    }
    if let Some(raw) = &environment.source {
        push(config.apply_source_language(raw), warnings);
    }
    if let Some(raw) = &environment.target {
        push(config.apply_target_language(raw), warnings);
    }
    if let Some(raw) = &environment.watch_root {
        push(config.apply_watch_root(raw), warnings);
    }
    if let Some(raw) = &environment.timeout_seconds {
        match raw.trim().parse::<i64>() {
            Ok(seconds) => push(config.apply_timeout_seconds(seconds), warnings),
            Err(_) => warnings.push(
                "invalid value for `ROBIN_TIMEOUT_SECONDS`: expected a whole number; using the previous value"
                    .to_owned(),
            ),
        }
    }
}

fn push(warning: Option<ConfigWarning>, warnings: &mut Vec<String>) {
    if let Some(warning) = warning {
        warnings.push(warning.to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(values: &[&str]) -> Vec<OsString> {
        values.iter().map(OsString::from).collect()
    }

    #[test]
    fn should_parse_a_path_and_the_known_options() {
        // Act
        let cli = Cli::parse(args(&[
            "src",
            "--config",
            "/tmp/config.toml",
            "--watch=/tmp/watched",
            "--engine=bing",
            "--diagnostics",
        ]))
        .expect("the command line is valid");

        // Assert
        assert_eq!(cli.path, Some(PathBuf::from("src")));
        assert_eq!(cli.config, Some(PathBuf::from("/tmp/config.toml")));
        assert_eq!(cli.watch, Some(PathBuf::from("/tmp/watched")));
        assert_eq!(
            cli.engine.map(|engine| engine.as_str().to_owned()),
            Some("bing".to_owned())
        );
        assert!(cli.diagnostics);
    }

    #[test]
    fn should_reject_an_unknown_option() {
        // Act
        let error = Cli::parse(args(&["--nope"])).expect_err("the option is unknown");

        // Assert
        assert_eq!(error, UsageError::UnknownOption("--nope".to_owned()));
    }

    #[test]
    fn should_reject_a_missing_option_value() {
        // Act
        let error = Cli::parse(args(&["--watch"])).expect_err("the value is missing");

        // Assert
        assert_eq!(error, UsageError::MissingValue("--watch".to_owned()));
    }

    #[test]
    fn should_reject_two_positional_paths() {
        // Act
        let error = Cli::parse(args(&["one", "two"])).expect_err("two paths are invalid");

        // Assert
        assert_eq!(error, UsageError::TooManyPaths);
    }

    #[test]
    fn should_reject_an_engine_that_looks_like_an_option() {
        // Act
        let error = Cli::parse(args(&["--engine", "--help"])).expect_err("the engine is invalid");

        // Assert
        assert!(matches!(error, UsageError::InvalidEngine(_)));
    }

    #[test]
    fn should_let_the_command_line_win_over_the_environment_and_the_file() {
        // Arrange
        let mut file = Config::new();
        file.apply_engine("deepl");
        let loaded = LoadedConfig {
            config: file,
            warnings: Vec::new(),
            path: PathBuf::from("/tmp/config.toml"),
            found: true,
        };
        let environment = EnvConfig {
            engine: Some("bing".to_owned()),
            ..EnvConfig::default()
        };
        let cli = Cli {
            engine: Some(Engine::parse("google").expect("google is valid")),
            ..Cli::default()
        };

        // Act
        let (config, warnings) = resolve(loaded, &environment, &cli, None);

        // Assert
        assert_eq!(config.engine().as_str(), "google");
        assert!(warnings.is_empty());
    }

    #[test]
    fn should_let_the_environment_win_over_the_file() {
        // Arrange
        let mut file = Config::new();
        file.apply_engine("deepl");
        let loaded = LoadedConfig {
            config: file,
            warnings: Vec::new(),
            path: PathBuf::from("/tmp/config.toml"),
            found: true,
        };
        let environment = EnvConfig {
            engine: Some("bing".to_owned()),
            ..EnvConfig::default()
        };

        // Act
        let (config, _) = resolve(loaded, &environment, &Cli::default(), None);

        // Assert
        assert_eq!(config.engine().as_str(), "bing");
    }

    #[test]
    fn should_warn_and_keep_the_previous_value_when_the_environment_timeout_is_invalid() {
        // Arrange
        let loaded = LoadedConfig {
            config: Config::new(),
            warnings: Vec::new(),
            path: PathBuf::from("/tmp/config.toml"),
            found: true,
        };
        let environment = EnvConfig {
            timeout_seconds: Some("soon".to_owned()),
            ..EnvConfig::default()
        };

        // Act
        let (config, warnings) = resolve(loaded, &environment, &Cli::default(), None);

        // Assert
        assert_eq!(config.timeout(), robin_core::config::DEFAULT_TIMEOUT);
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].contains("ROBIN_TIMEOUT_SECONDS"));
    }

    #[test]
    fn should_accept_a_bare_alias_from_the_environment() {
        // Arrange
        let loaded = LoadedConfig {
            config: Config::new(),
            warnings: Vec::new(),
            path: PathBuf::from("/tmp/config.toml"),
            found: true,
        };
        let environment = EnvConfig {
            target: Some("pt".to_owned()),
            ..EnvConfig::default()
        };

        // Act
        let (config, warnings) = resolve(loaded, &environment, &Cli::default(), None);

        // Assert
        assert_eq!(config.target().as_str(), "pt");
        assert!(warnings.is_empty());
    }
}
