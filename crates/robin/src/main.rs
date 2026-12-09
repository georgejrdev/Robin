//! Robin's composition root: command line, configuration precedence, and the
//! wiring of adapters into the runtime.
//!
//! Exit codes follow D50: `q` is 0, `Ctrl-C` is 130, a startup error is 1, and a
//! usage error is 2. `--help` and `--version` exit 0.

#![forbid(unsafe_code)]

mod cli;
mod diagnostics;
mod logging;

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;

use robin_adapters::catalog::FsCatalog;
use robin_adapters::clipboard::ArboardClipboard;
use robin_adapters::config::ConfigFile;
use robin_adapters::files::FsFiles;
use robin_adapters::git::GitCli;
use robin_adapters::monitor::SysMonitor;
use robin_adapters::translator::TransCli;
use robin_adapters::watch::NotifyWatcher;
use robin_core::config::{Config, ConfigWarning, LoadedConfig, expand_home};
use robin_core::sanitize::external_text;
use robin_tui::app::{App, Session};
use robin_tui::run::Runtime;

use crate::cli::{Cli, EnvConfig};

fn main() {
    std::process::exit(run());
}

fn run() -> i32 {
    let cli = match Cli::parse(env::args_os().skip(1)) {
        Ok(cli) => cli,
        Err(error) => {
            eprintln!("robin: {error}");
            eprintln!("try `robin --help`");
            return 2;
        }
    };

    if cli.help {
        print!("{}", cli::USAGE);
        return 0;
    }

    if cli.version {
        println!("robin {}", env!("CARGO_PKG_VERSION"));
        return 0;
    }

    let logger = logging::Logger::from_env();

    let cwd = match env::current_dir() {
        Ok(cwd) => cwd,
        Err(error) => {
            eprintln!("robin: cannot read the working directory: {error}");
            return 1;
        }
    };

    let start = match start_directory(cli.path.as_deref(), &cwd) {
        Ok(path) => path,
        Err(message) => {
            eprintln!("robin: {message}");
            logger.error(&message);
            return 1;
        }
    };

    let repository = discover_repo(&start);
    let in_repo = repository.is_some();
    let repo_root = repository.unwrap_or_else(|| start.clone());
    let home = env::var_os("HOME").map(PathBuf::from);

    let cli_watch = cli
        .watch
        .as_deref()
        .map(|path| resolve_watch(&path.to_string_lossy(), &repo_root, home.as_deref()));

    let loaded = read_config(cli.config.as_deref());
    let config_path = loaded.path.clone();
    let config_found = loaded.found;

    let environment = EnvConfig::from_env();
    let (config, mut warnings) = cli::resolve(loaded, &environment, &cli, cli_watch.as_deref());

    if cli.config.is_some() && !config_found {
        warnings.push(format!(
            "the configuration file `{}` does not exist; using the defaults and the environment",
            external_text(&config_path.to_string_lossy())
        ));
    }

    warn_about_missing_tools(&mut warnings);

    logger.debug(&format!(
        "configuration: `{}` ({})",
        config_path.display(),
        if config_found { "found" } else { "not found" }
    ));

    let watch_root = config
        .watch_root()
        .map(|raw| resolve_watch(&raw.to_string_lossy(), &repo_root, home.as_deref()))
        .unwrap_or_else(|| repo_root.clone());

    for warning in &warnings {
        logger.warn(warning);
    }
    logger.info(&format!(
        "starting in `{}`, watching `{}`",
        repo_root.display(),
        watch_root.display()
    ));

    if cli.diagnostics {
        let facts = diagnostics::collect(&config, &config_path, config_found, &watch_root, in_repo);
        print!("{}", diagnostics::render(&facts));
        return 0;
    }

    let session = Session {
        repo_root: repo_root.clone(),
        watch_root,
        in_repo,
        engine: config.engine().clone(),
        source: config.source().clone(),
        target: config.target().clone(),
        warnings,
    };

    let app = App::new(
        session,
        Box::new(FsFiles),
        Box::new(ArboardClipboard::new()),
        Box::new(SysMonitor::new()),
    );

    let runtime = Runtime::new(
        app,
        Arc::new(FsCatalog),
        Arc::new(GitCli::new(repo_root.clone())),
        Arc::new(TransCli::new(config.engine().clone(), config.timeout())),
        Arc::new(NotifyWatcher::new()),
    );

    let code = runtime.run();
    logger.info(&format!("exiting with {code}"));
    code
}

/// Resolves the starting directory, which must exist and be a directory.
fn start_directory(argument: Option<&Path>, cwd: &Path) -> Result<PathBuf, String> {
    let candidate = argument.map_or_else(
        || cwd.to_path_buf(),
        |path| {
            if path.is_absolute() {
                path.to_path_buf()
            } else {
                cwd.join(path)
            }
        },
    );

    let metadata = fs::metadata(&candidate).map_err(|error| {
        format!(
            "`{}` cannot be opened: {error}",
            external_text(&candidate.to_string_lossy())
        )
    })?;

    if !metadata.is_dir() {
        return Err(format!(
            "`{}` is not a directory",
            external_text(&candidate.to_string_lossy())
        ));
    }

    candidate.canonicalize().map_err(|error| {
        format!(
            "`{}` cannot be resolved: {error}",
            external_text(&candidate.to_string_lossy())
        )
    })
}

/// Makes `path` absolute against `cwd`, resolving symlinks when possible.
fn absolute(path: &Path, cwd: &Path) -> PathBuf {
    let joined = if path.is_absolute() {
        path.to_path_buf()
    } else {
        cwd.join(path)
    };

    joined.canonicalize().unwrap_or(joined)
}

/// Expands a leading `~` and makes `raw` absolute against `base`.
///
/// The composition root resolves every watched path against the repository
/// root (D81), so `--watch`, `ROBIN_WATCH_ROOT`, and `watch_root` share one
/// rule. Existence is not required; a path that does not canonicalise is kept
/// as the joined path.
fn resolve_watch(raw: &str, base: &Path, home: Option<&Path>) -> PathBuf {
    let expanded = expand_home(raw, home);
    absolute(&expanded, base)
}

/// Finds the repository root, or `None` when git is missing or says no.
fn discover_repo(start: &Path) -> Option<PathBuf> {
    let output = Command::new("git")
        .arg("-C")
        .arg(start)
        .arg("rev-parse")
        .arg("--show-toplevel")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;

    if !output.status.success() {
        return None;
    }

    let text = String::from_utf8_lossy(&output.stdout);
    let root = PathBuf::from(text.trim());
    if root.as_os_str().is_empty() {
        return None;
    }

    Some(root.canonicalize().unwrap_or(root))
}

/// Reads the configuration file, or builds the defaults when no path exists.
fn read_config(explicit: Option<&Path>) -> LoadedConfig {
    let reader = match explicit {
        Some(path) => Some(ConfigFile::at(path)),
        None => ConfigFile::default_path().map(ConfigFile::at),
    };

    reader.map_or_else(
        || LoadedConfig {
            config: Config::new(),
            warnings: Vec::<ConfigWarning>::new(),
            path: PathBuf::from("-"),
            found: false,
        },
        |reader| reader.read(),
    )
}

fn warn_about_missing_tools(warnings: &mut Vec<String>) {
    if diagnostics::find_on_path("trans").is_none() {
        warnings.push(
            "translate-shell (`trans`) was not found on PATH; translation is unavailable until it is installed"
                .to_owned(),
        );
        return;
    }

    if diagnostics::find_on_path("gawk").is_none() {
        warnings.push("`gawk` was not found on PATH; `trans` needs it for some engines".to_owned());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_reject_a_starting_path_that_does_not_exist() {
        // Act
        let result = start_directory(Some(Path::new("/definitely/not/here")), Path::new("/"));

        // Assert
        assert!(result.is_err());
    }

    #[test]
    fn should_reject_a_starting_path_that_is_a_file() {
        // Arrange
        let file = env::current_exe().expect("the test binary has a path");

        // Act
        let result = start_directory(Some(&file), Path::new("/"));

        // Assert
        assert!(result.is_err());
    }

    #[test]
    fn should_make_a_relative_watch_path_absolute() {
        // Act
        let path = absolute(Path::new("logs"), Path::new("/tmp/project"));

        // Assert
        assert_eq!(path, PathBuf::from("/tmp/project/logs"));
    }

    #[test]
    fn should_keep_an_absolute_watch_path() {
        // Act
        let path = absolute(Path::new("/var/log"), Path::new("/tmp/project"));

        // Assert
        assert_eq!(path, PathBuf::from("/var/log"));
    }

    #[test]
    fn should_resolve_a_relative_watch_path_against_the_repository_root() {
        // Act
        let path = resolve_watch("subdir", Path::new("/repo"), None);

        // Assert
        assert_eq!(path, PathBuf::from("/repo/subdir"));
    }

    #[test]
    fn should_expand_a_tilde_watch_path_before_resolving_it() {
        // Act
        let path = resolve_watch("~/logs", Path::new("/repo"), Some(Path::new("/home/user")));

        // Assert
        assert_eq!(path, PathBuf::from("/home/user/logs"));
    }

    #[test]
    fn should_keep_an_absolute_watch_path_when_it_is_resolved() {
        // Act
        let path = resolve_watch(
            "/var/log",
            Path::new("/repo"),
            Some(Path::new("/home/user")),
        );

        // Assert
        assert_eq!(path, PathBuf::from("/var/log"));
    }

    #[test]
    fn should_build_defaults_when_the_configuration_path_is_absent() {
        // Act
        let loaded = read_config(Some(Path::new("/definitely/not/here.toml")));

        // Assert
        assert!(!loaded.found);
        assert_eq!(loaded.config, Config::new());
    }
}
