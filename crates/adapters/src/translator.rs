//! `translate-shell` (`trans`) subprocess adapter (D34, D64).
//!
//! Every invocation uses a fixed argv — `-b`, `-s <code>`, `-t <code>`,
//! `-engine <name>` — and the text on standard input. No shell is involved, so
//! neither the text nor a language code can be interpreted as syntax. `-b` is
//! mandatory: verbose output would break the single-block `[2] Result` panel.

use std::ffi::OsString;
use std::io;
use std::process::Command;
use std::time::Duration;

use robin_core::config::Engine;
use robin_core::sanitize::external_text;
use robin_core::translator::{TranslateError, Translation, TranslationRequest, Translator};

use crate::process::{self, ProcessError};

/// The output cap. `trans -b` returns one short block, so this is generous.
const TRANS_CAP: usize = 1024 * 1024;

/// How many characters of a tool message are kept for the modal.
const DETAIL_LIMIT: usize = 240;

/// Runs `trans` on the local machine.
#[derive(Debug, Clone)]
pub struct TransCli {
    program: OsString,
    engine: Engine,
    timeout: Duration,
    cap: usize,
}

impl TransCli {
    /// Creates an adapter for the given engine and timeout.
    pub fn new(engine: Engine, timeout: Duration) -> Self {
        Self {
            program: OsString::from("trans"),
            engine,
            timeout,
            cap: TRANS_CAP,
        }
    }

    #[cfg(test)]
    fn with_limits(
        program: impl Into<OsString>,
        engine: Engine,
        timeout: Duration,
        cap: usize,
    ) -> Self {
        Self {
            program: program.into(),
            engine,
            timeout,
            cap,
        }
    }
}

impl Translator for TransCli {
    fn translate(&self, request: &TranslationRequest) -> Result<Translation, TranslateError> {
        if request.text().trim().is_empty() {
            return Err(TranslateError::EmptyInput);
        }

        let mut command = Command::new(&self.program);
        command
            .arg("-b")
            .arg("-s")
            .arg(request.source().as_str())
            .arg("-t")
            .arg(request.target().as_str())
            .arg("-engine")
            .arg(self.engine.as_str());

        let captured = match process::run(
            command,
            Some(request.text().as_bytes()),
            self.timeout,
            self.cap,
        ) {
            Ok(captured) => captured,
            Err(ProcessError::Spawn(error)) => {
                return Err(if error.kind() == io::ErrorKind::NotFound {
                    TranslateError::MissingDependency
                } else {
                    TranslateError::Failed {
                        detail: external_text(&error.to_string()),
                    }
                });
            }
            Err(ProcessError::Wait(error)) => {
                return Err(TranslateError::Failed {
                    detail: external_text(&error.to_string()),
                });
            }
            Err(ProcessError::Timeout) => return Err(TranslateError::Timeout),
        };

        if captured.stdout_truncated {
            return Err(TranslateError::Failed {
                detail: "trans output exceeded the 1 MiB cap".to_owned(),
            });
        }

        let stdout = String::from_utf8_lossy(&captured.stdout);
        if !captured.status.success() {
            return Err(failure(&captured.stderr, captured.stderr_truncated));
        }

        let translated = stdout.trim();
        if translated.is_empty() {
            return Err(TranslateError::EmptyOutput);
        }

        Ok(Translation::new(translated))
    }
}

fn failure(stderr: &[u8], truncated: bool) -> TranslateError {
    let raw = String::from_utf8_lossy(stderr);
    let lowered = raw.to_lowercase();
    if lowered.contains("rate limit") || lowered.contains("did not return results") {
        return TranslateError::RateLimited {
            detail: detail(&raw, truncated),
        };
    }

    TranslateError::Failed {
        detail: detail(&raw, truncated),
    }
}

fn detail(message: &str, truncated: bool) -> String {
    let cleaned = external_text(message.trim());
    if cleaned.is_empty() {
        return "no message from trans".to_owned();
    }

    let mut detail: String = cleaned.chars().take(DETAIL_LIMIT).collect();
    if truncated {
        detail.push_str(" (truncated)");
    }

    detail
}

#[cfg(test)]
mod tests {
    use super::*;
    use robin_core::language;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;

    fn engine() -> Engine {
        Engine::google()
    }

    fn request(source: &str, target: &str, text: &str) -> TranslationRequest {
        TranslationRequest::new(
            text,
            language::find(source)
                .expect("the source exists")
                .code()
                .clone(),
            language::find(target)
                .expect("the target exists")
                .code()
                .clone(),
        )
    }

    fn stub(directory: &std::path::Path, body: &str) -> PathBuf {
        let path = directory.join("trans");
        fs::write(&path, format!("#!/bin/sh\n{body}\n")).expect("the stub is writable");
        let mut permissions = fs::metadata(&path).expect("the stub exists").permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&path, permissions).expect("the stub is executable");

        path
    }

    fn recording_stub(directory: &std::path::Path, output: &str) -> (PathBuf, PathBuf, PathBuf) {
        let argv = directory.join("argv");
        let input = directory.join("stdin");
        let body = format!(
            "printf '%s\\n' \"$@\" > '{argv}'\ncat > '{input}'\nprintf '{output}'\n",
            argv = argv.display(),
            input = input.display(),
        );

        (stub(directory, &body), argv, input)
    }

    #[test]
    fn should_pass_brief_mode_and_the_selected_pair_when_translating() {
        // Arrange
        let directory = tempfile::tempdir().expect("a temporary directory");
        let (program, argv, input) = recording_stub(directory.path(), "olá");
        let adapter = TransCli::with_limits(program, engine(), Duration::from_secs(2), 1024);
        let request = request("en", "pt-BR", "hello");

        // Act
        let translation = adapter.translate(&request).expect("the stub succeeds");

        // Assert
        assert_eq!(translation.text(), "olá");
        let recorded: Vec<String> = fs::read_to_string(argv)
            .expect("argv was recorded")
            .lines()
            .map(str::to_owned)
            .collect();
        assert_eq!(
            recorded,
            ["-b", "-s", "en", "-t", "pt-BR", "-engine", "google"]
        );
        assert_eq!(
            fs::read_to_string(input).expect("stdin was recorded"),
            "hello"
        );
    }

    #[test]
    fn should_change_the_pair_when_the_request_changes() {
        // Arrange
        let directory = tempfile::tempdir().expect("a temporary directory");
        let (program, argv, _input) = recording_stub(directory.path(), "olá");
        let adapter = TransCli::with_limits(program, engine(), Duration::from_secs(2), 1024);

        // Act
        adapter
            .translate(&request("en", "pt-BR", "hello"))
            .expect("the first call succeeds");
        let first = fs::read_to_string(&argv).expect("argv was recorded");
        adapter
            .translate(&request("ja", "pt-PT", "hello"))
            .expect("the second call succeeds");
        let second = fs::read_to_string(argv).expect("argv was recorded");

        // Assert
        assert!(first.contains("-t\npt-BR"));
        assert!(second.contains("-s\nja"));
        assert!(second.contains("-t\npt-PT"));
    }

    #[test]
    fn should_pass_the_configured_engine_when_it_is_overridden() {
        // Arrange
        let directory = tempfile::tempdir().expect("a temporary directory");
        let (program, argv, _input) = recording_stub(directory.path(), "olá");
        let adapter = TransCli::with_limits(
            program,
            Engine::parse("bing").expect("bing is valid"),
            Duration::from_secs(2),
            1024,
        );

        // Act
        adapter
            .translate(&request("en", "pt-BR", "hello"))
            .expect("the stub succeeds");

        // Assert
        let recorded = fs::read_to_string(argv).expect("argv was recorded");
        assert!(recorded.contains("-engine\nbing"));
    }

    #[test]
    fn should_report_rate_limited_when_the_engine_says_so() {
        // Arrange
        let directory = tempfile::tempdir().expect("a temporary directory");
        let program = stub(
            directory.path(),
            "printf 'Google did not return results because rate limiting is in effect.\\n' >&2\nexit 1",
        );
        let adapter = TransCli::with_limits(program, engine(), Duration::from_secs(2), 1024);

        // Act
        let result = adapter.translate(&request("en", "pt-BR", "hello"));

        // Assert
        assert!(matches!(result, Err(TranslateError::RateLimited { .. })));
    }

    #[test]
    fn should_report_empty_output_when_the_stub_prints_nothing() {
        // Arrange
        let directory = tempfile::tempdir().expect("a temporary directory");
        let program = stub(directory.path(), "printf '\\n'");
        let adapter = TransCli::with_limits(program, engine(), Duration::from_secs(2), 1024);

        // Act
        let result = adapter.translate(&request("en", "pt-BR", "hello"));

        // Assert
        assert_eq!(result, Err(TranslateError::EmptyOutput));
    }

    #[test]
    fn should_report_missing_dependency_when_trans_is_not_installed() {
        // Arrange
        let adapter =
            TransCli::with_limits("/nonexistent/trans", engine(), Duration::from_secs(2), 1024);

        // Act
        let result = adapter.translate(&request("en", "pt-BR", "hello"));

        // Assert
        assert_eq!(result, Err(TranslateError::MissingDependency));
    }

    #[test]
    fn should_report_timeout_when_trans_outlives_the_deadline() {
        // Arrange
        let directory = tempfile::tempdir().expect("a temporary directory");
        let program = stub(directory.path(), "sleep 5");
        let adapter = TransCli::with_limits(program, engine(), Duration::from_millis(50), 1024);

        // Act
        let result = adapter.translate(&request("en", "pt-BR", "hello"));

        // Assert
        assert_eq!(result, Err(TranslateError::Timeout));
    }

    #[test]
    fn should_refuse_empty_input_without_spawning() {
        // Arrange
        let adapter =
            TransCli::with_limits("/nonexistent/trans", engine(), Duration::from_secs(2), 1024);

        // Act
        let result = adapter.translate(&request("en", "pt-BR", "   \n"));

        // Assert
        assert_eq!(result, Err(TranslateError::EmptyInput));
    }

    #[test]
    fn should_strip_an_escape_sequence_when_trans_emits_one() {
        // Arrange
        let directory = tempfile::tempdir().expect("a temporary directory");
        let program = stub(directory.path(), "printf 'ol\\033]0;pwned\\007á'");
        let adapter = TransCli::with_limits(program, engine(), Duration::from_secs(2), 1024);

        // Act
        let translation = adapter
            .translate(&request("en", "pt-BR", "hello"))
            .expect("the stub succeeds");

        // Assert
        assert_eq!(translation.text(), "ol]0;pwnedá");
    }
}
