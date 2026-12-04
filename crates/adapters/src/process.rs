//! Bounded subprocess execution shared by the git and translator adapters.
//!
//! `std` has no timed wait, so the child is polled and killed at the deadline.
//! Both pipes are drained by reader threads even after the cap is reached: a
//! process that fills its pipe must never be able to block forever while the
//! adapter waits for it to exit (D23, D34, D44).

use std::io::{self, Read};
#[cfg(unix)]
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

/// The interval between `try_wait` polls.
const POLL_INTERVAL: Duration = Duration::from_millis(5);

/// How many times a spawn is retried on `ETXTBSY`.
///
/// Linux returns `Text file busy` when a file is executed while another process
/// still holds it open for writing. A script or binary being replaced while
/// Robin starts is the normal way to hit this, and the window is milliseconds.
const SPAWN_ATTEMPTS: usize = 20;

/// The Linux `ETXTBSY` errno.
const ETXTBSY: i32 = 26;

/// Bytes captured from one pipe, plus whether the pipe produced more.
#[derive(Debug)]
pub(crate) struct Captured {
    /// The exit status of the child.
    pub status: ExitStatus,
    /// Up to the cap of standard output.
    pub stdout: Vec<u8>,
    /// Up to the cap of standard error.
    pub stderr: Vec<u8>,
    /// Whether standard output exceeded the cap.
    pub stdout_truncated: bool,
    /// Whether standard error exceeded the cap.
    pub stderr_truncated: bool,
}

/// Why a child process could not be run to completion.
#[derive(Debug)]
pub(crate) enum ProcessError {
    /// The process could not be spawned.
    Spawn(io::Error),
    /// Waiting for the process failed.
    Wait(io::Error),
    /// The deadline passed before the process exited.
    Timeout,
}

/// Runs a command with optional standard input, a deadline, and a per-pipe cap.
/// How long to wait for a pipe reader after the child is gone.
///
/// A descendant that escaped the process group can keep a pipe open. The
/// adapter must not hang on it; one second is enough for the normal case and
/// bounds the pathological one.
const READER_GRACE: Duration = Duration::from_secs(1);

/// Runs a command with optional standard input, a deadline, and a per-pipe cap.
pub(crate) fn run(
    mut command: Command,
    stdin: Option<&[u8]>,
    timeout: Duration,
    cap: usize,
) -> Result<Captured, ProcessError> {
    command
        .stdin(if stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = spawn(&mut command)?;

    let writer = stdin.map(|bytes| {
        let mut pipe = child.stdin.take().expect("stdin was piped");
        let bytes = bytes.to_vec();
        thread::spawn(move || {
            use std::io::Write;
            let _ = pipe.write_all(&bytes);
        })
    });

    let stdout = child.stdout.take().expect("stdout was piped");
    let stderr = child.stderr.take().expect("stderr was piped");
    let (stdout_tx, stdout_rx) = mpsc::channel();
    let (stderr_tx, stderr_rx) = mpsc::channel();
    let stdout_reader = thread::spawn(move || {
        let _ = stdout_tx.send(read_capped(stdout, cap));
    });
    let stderr_reader = thread::spawn(move || {
        let _ = stderr_tx.send(read_capped(stderr, cap));
    });

    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {}
            Err(error) => {
                stop(&mut child);
                let _ = receive(stdout_rx, stdout_reader);
                let _ = receive(stderr_rx, stderr_reader);
                return Err(ProcessError::Wait(error));
            }
        }

        if Instant::now() >= deadline {
            stop(&mut child);
            let _ = receive(stdout_rx, stdout_reader);
            let _ = receive(stderr_rx, stderr_reader);
            return Err(ProcessError::Timeout);
        }

        thread::sleep(POLL_INTERVAL);
    };

    if let Some(writer) = writer {
        let _ = writer.join();
    }

    let (stdout, stdout_truncated) = receive(stdout_rx, stdout_reader);
    let (stderr, stderr_truncated) = receive(stderr_rx, stderr_reader);

    Ok(Captured {
        status,
        stdout,
        stderr,
        stdout_truncated,
        stderr_truncated,
    })
}

/// Waits for one reader's result, bounded by [`READER_GRACE`].
fn receive(
    receiver: mpsc::Receiver<(Vec<u8>, bool)>,
    reader: thread::JoinHandle<()>,
) -> (Vec<u8>, bool) {
    match receiver.recv_timeout(READER_GRACE) {
        Ok(result) => {
            let _ = reader.join();
            result
        }
        Err(_) => (Vec::new(), true),
    }
}

fn spawn(command: &mut Command) -> Result<Child, ProcessError> {
    // A dedicated process group lets `stop` kill descendants that inherited
    // the pipes, not just the direct child.
    #[cfg(unix)]
    command.process_group(0);

    let mut attempt = 0;

    loop {
        match command.spawn() {
            Ok(child) => return Ok(child),
            Err(error) if error.raw_os_error() == Some(ETXTBSY) && attempt < SPAWN_ATTEMPTS => {
                // Another process still holds the file open for writing. Give
                // it a moment instead of reporting a spurious failure.
                attempt += 1;
                thread::sleep(POLL_INTERVAL);
            }
            Err(error) => return Err(ProcessError::Spawn(error)),
        }
    }
}

fn stop(child: &mut std::process::Child) {
    #[cfg(unix)]
    {
        // `process_group(0)` made the child the leader of its own group, so
        // its pid is the group id. Killing the group takes down descendants
        // that inherited the pipes, not just the direct child.
        if let Some(pid) = rustix::process::Pid::from_raw(child.id() as i32) {
            let _ = rustix::process::kill_process_group(pid, rustix::process::Signal::KILL);
        }
    }

    let _ = child.kill();
    let _ = child.wait();
}

/// Reads a pipe up to `cap`, draining the rest so the child can exit.
fn read_capped(mut reader: impl Read, cap: usize) -> (Vec<u8>, bool) {
    let mut captured = Vec::new();
    let mut truncated = false;
    let mut buffer = [0_u8; 8192];

    loop {
        match reader.read(&mut buffer) {
            Ok(0) => return (captured, truncated),
            Ok(read) => {
                let remaining = cap.saturating_sub(captured.len());
                if remaining == 0 {
                    truncated = true;
                    continue;
                }

                let take = remaining.min(read);
                captured.extend_from_slice(&buffer[..take]);
                truncated |= take < read;
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => return (captured, truncated),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shell(script: &str) -> Command {
        let mut command = Command::new("sh");
        command.args(["-c", script]);
        command
    }

    #[test]
    fn should_capture_the_output_when_the_command_succeeds() {
        // Act
        let captured = run(shell("printf hello"), None, Duration::from_secs(2), 1024)
            .expect("the command runs");

        // Assert
        assert!(captured.status.success());
        assert_eq!(captured.stdout, b"hello");
        assert!(!captured.stdout_truncated);
    }

    #[test]
    fn should_pass_standard_input_when_provided() {
        // Act
        let captured = run(shell("cat"), Some(b"payload"), Duration::from_secs(2), 1024)
            .expect("the command runs");

        // Assert
        assert_eq!(captured.stdout, b"payload");
    }

    #[test]
    fn should_report_truncation_when_the_output_exceeds_the_cap() {
        // Act
        let captured = run(
            shell("printf 'abcdefghij'"),
            None,
            Duration::from_secs(2),
            4,
        )
        .expect("the command runs");

        // Assert
        assert_eq!(captured.stdout, b"abcd");
        assert!(captured.stdout_truncated);
    }

    #[test]
    fn should_kill_the_child_when_the_deadline_passes() {
        // Act
        let result = run(shell("sleep 5"), None, Duration::from_millis(50), 1024);

        // Assert
        assert!(matches!(result, Err(ProcessError::Timeout)));
    }

    #[test]
    fn should_kill_descendants_when_the_deadline_passes() {
        // Arrange: the background child inherits stdout, so killing only the
        // shell would leave the pipe open.
        let directory = tempfile::tempdir().expect("a temporary directory");
        let pidfile = directory.path().join("pid");
        let script = format!("sleep 5 & echo $! > '{}'; wait", pidfile.display());

        // Act
        let result = run(shell(&script), None, Duration::from_millis(100), 1024);

        // Assert
        assert!(matches!(result, Err(ProcessError::Timeout)));
        let pid = std::fs::read_to_string(&pidfile).expect("the child wrote its pid");
        thread::sleep(Duration::from_millis(500));
        let alive = Command::new("kill")
            .args(["-0", pid.trim()])
            .status()
            .expect("kill runs")
            .success();
        assert!(!alive, "the descendant survived the timeout");
    }
}
