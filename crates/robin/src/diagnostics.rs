//! Environment facts for `robin --diagnostics` (D52, AC-22).
//!
//! The report answers the questions a bug report would otherwise need: the
//! version, where configuration was read from, which external tools exist, and
//! whether the embedded language table still matches the installed `trans`.
//! It never prints file contents, environment secrets, or translated text.

use std::env;
use std::fmt::Write;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use robin_core::config::Config;
use robin_core::language;

/// One external program the report checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tool {
    /// The program name.
    pub name: &'static str,
    /// Where it was found, if anywhere.
    pub path: Option<PathBuf>,
}

/// Everything `--diagnostics` prints.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Facts {
    /// The binary version.
    pub version: &'static str,
    /// The configuration path that was consulted.
    pub config_path: PathBuf,
    /// Whether that file existed.
    pub config_found: bool,
    /// The engine passed to `trans`.
    pub engine: String,
    /// The configured source code.
    pub source: String,
    /// The configured target code.
    pub target: String,
    /// The folder `[2]` watches.
    pub watch_root: PathBuf,
    /// A short description of the watch root's state.
    pub watch_status: &'static str,
    /// Whether a git repository was found.
    pub in_repo: bool,
    /// The external tools checked.
    pub tools: Vec<Tool>,
    /// How many languages are embedded in the binary.
    pub embedded_languages: usize,
    /// How many `trans -list-all` reported, when it could be run.
    pub installed_languages: Option<usize>,
    /// The terminal size, when the terminal answered.
    pub terminal_size: Option<(u16, u16)>,
    /// `TERM`, when set.
    pub term: Option<String>,
    /// `COLORTERM`, when set.
    pub colorterm: Option<String>,
    /// Whether the terminal advertises direct colour.
    pub truecolor: bool,
    /// The clipboard backend that will be used.
    pub clipboard: &'static str,
}

/// Collects the facts from a resolved configuration.
pub fn collect(
    config: &Config,
    config_path: &Path,
    config_found: bool,
    watch_root: &Path,
    in_repo: bool,
) -> Facts {
    let embedded_languages = language::all().len();
    let tools: Vec<Tool> = ["trans", "gawk", "git"]
        .into_iter()
        .map(|name| Tool {
            name,
            path: find_on_path(name),
        })
        .collect();

    let installed_languages = tools
        .iter()
        .find(|tool| tool.name == "trans")
        .and_then(|tool| tool.path.as_deref())
        .and_then(installed_language_count);

    let term = env::var("TERM").ok();
    let colorterm = env::var("COLORTERM").ok();
    let truecolor = colorterm.as_deref().is_some_and(|value| {
        value.eq_ignore_ascii_case("truecolor") || value.eq_ignore_ascii_case("24bit")
    });

    Facts {
        version: env!("CARGO_PKG_VERSION"),
        config_path: config_path.to_path_buf(),
        config_found,
        engine: config.engine().as_str().to_owned(),
        source: config.source().as_str().to_owned(),
        target: config.target().as_str().to_owned(),
        watch_root: watch_root.to_path_buf(),
        watch_status: watch_status(watch_root),
        in_repo,
        tools,
        embedded_languages,
        installed_languages,
        terminal_size: crossterm::terminal::size().ok(),
        term,
        colorterm,
        truecolor,
        clipboard: clipboard_backend(),
    }
}

/// Renders the report as plain text, one fact per line.
pub fn render(facts: &Facts) -> String {
    let mut out = String::new();

    let _ = writeln!(out, "robin {}", facts.version);
    let _ = writeln!(
        out,
        "config: {} ({})",
        facts.config_path.display(),
        if facts.config_found {
            "found"
        } else {
            "not found"
        }
    );
    let _ = writeln!(out, "engine: {}", facts.engine);
    let _ = writeln!(
        out,
        "languages: {} -> {} (embedded table: {})",
        facts.source, facts.target, facts.embedded_languages
    );
    let _ = writeln!(
        out,
        "watch root: {} ({})",
        facts.watch_root.display(),
        facts.watch_status
    );
    let _ = writeln!(
        out,
        "repository: {}",
        if facts.in_repo { "yes" } else { "no" }
    );

    for tool in &facts.tools {
        match &tool.path {
            Some(path) => {
                let _ = writeln!(out, "{}: {}", tool.name, path.display());
            }
            None => {
                let _ = writeln!(out, "{}: not found", tool.name);
            }
        }
    }

    match facts.installed_languages {
        Some(count) if count == facts.embedded_languages => {
            let _ = writeln!(
                out,
                "languages installed: {count} (matches the embedded table)"
            );
        }
        Some(count) => {
            let _ = writeln!(
                out,
                "languages installed: {count} (differs from the embedded table)"
            );
        }
        None => {
            let _ = writeln!(out, "languages installed: unknown");
        }
    }

    let size = facts.terminal_size.map_or_else(
        || "unknown".to_owned(),
        |(width, height)| format!("{width}x{height}"),
    );
    let term = facts.term.as_deref().unwrap_or("unset");
    let colorterm = facts.colorterm.as_deref().unwrap_or("unset");
    let _ = writeln!(
        out,
        "terminal: {size}, TERM={term}, COLORTERM={colorterm}, truecolor={}",
        if facts.truecolor { "yes" } else { "no" }
    );
    let _ = writeln!(out, "clipboard: {}", facts.clipboard);

    out
}

/// Finds `program` in `PATH`.
pub fn find_on_path(program: &str) -> Option<PathBuf> {
    let path = env::var_os("PATH")?;
    find_in(&path, program)
}

fn find_in(path: &std::ffi::OsStr, program: &str) -> Option<PathBuf> {
    env::split_paths(path)
        .map(|directory| directory.join(program))
        .find(|candidate| is_executable(candidate))
}

fn is_executable(path: &Path) -> bool {
    fs::metadata(path)
        .map(|metadata| metadata.is_file())
        .unwrap_or(false)
        && is_executable_mode(path)
}

#[cfg(unix)]
fn is_executable_mode(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;

    fs::metadata(path)
        .map(|metadata| metadata.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

#[cfg(not(unix))]
fn is_executable_mode(_path: &Path) -> bool {
    true
}

fn installed_language_count(trans: &Path) -> Option<usize> {
    let output = Command::new(trans).arg("-list-all").output().ok()?;
    if !output.status.success() {
        return None;
    }

    Some(count_language_lines(&String::from_utf8_lossy(
        &output.stdout,
    )))
}

fn count_language_lines(output: &str) -> usize {
    output
        .lines()
        .filter(|line| {
            line.split_whitespace().next().is_some_and(|code| {
                !code.is_empty()
                    && code
                        .chars()
                        .all(|character| character.is_ascii_alphanumeric() || character == '-')
            })
        })
        .count()
}

fn watch_status(root: &Path) -> &'static str {
    match fs::metadata(root) {
        Ok(metadata) if !metadata.is_dir() => "exists, not a directory",
        Ok(_) => {
            if fs::read_dir(root).is_ok() {
                "exists, readable"
            } else {
                "exists, not readable"
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => "does not exist",
        Err(_) => "cannot be inspected",
    }
}

fn clipboard_backend() -> &'static str {
    if cfg!(target_os = "linux") {
        if env::var_os("WAYLAND_DISPLAY").is_some() {
            "arboard (Wayland)"
        } else if env::var_os("DISPLAY").is_some() {
            "arboard (X11)"
        } else {
            "arboard (no display detected)"
        }
    } else {
        "arboard"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use robin_core::config::Config;

    const FIXTURE: &str = include_str!("../../core/fixtures/trans-list-all.txt");

    #[test]
    fn should_count_the_fixture_as_the_embedded_table_size() {
        // Act
        let counted = count_language_lines(FIXTURE);

        // Assert
        assert_eq!(counted, 159);
        assert_eq!(counted, language::all().len());
    }

    #[test]
    fn should_ignore_a_line_that_does_not_start_with_a_code() {
        // Arrange
        let output = "en English English\n\n  \n## heading ##\npt-BR Portuguese Portuguese\n";

        // Act
        let counted = count_language_lines(output);

        // Assert
        assert_eq!(counted, 2);
    }

    #[test]
    fn should_render_the_version_and_the_engine_without_config_contents() {
        // Arrange
        let config = Config::new();
        let facts = Facts {
            version: "0.1.0",
            config_path: PathBuf::from("/tmp/config.toml"),
            config_found: false,
            engine: "google".to_owned(),
            source: "en".to_owned(),
            target: "pt-BR".to_owned(),
            watch_root: PathBuf::from("/tmp/project"),
            watch_status: "exists, readable",
            in_repo: true,
            tools: vec![Tool {
                name: "trans",
                path: Some(PathBuf::from("/usr/bin/trans")),
            }],
            embedded_languages: 159,
            installed_languages: Some(159),
            terminal_size: Some((120, 40)),
            term: Some("xterm-256color".to_owned()),
            colorterm: None,
            truecolor: false,
            clipboard: "arboard (X11)",
        };
        let _ = config;

        // Act
        let report = render(&facts);

        // Assert
        assert!(report.contains("robin 0.1.0"));
        assert!(report.contains("engine: google"));
        assert!(report.contains("trans: /usr/bin/trans"));
        assert!(report.contains("matches the embedded table"));
        assert!(report.contains("terminal: 120x40"));
    }

    #[test]
    fn should_report_a_configuration_file_that_is_absent() {
        // Arrange
        let config = Config::new();
        let facts = collect(
            &config,
            Path::new("/tmp/absent.toml"),
            false,
            Path::new("/tmp"),
            false,
        );

        // Act
        let report = render(&facts);

        // Assert
        assert!(report.contains("not found"));
        assert!(report.contains("repository: no"));
    }
}
