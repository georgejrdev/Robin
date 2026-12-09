//! Terminal lifecycle and the event loop.
//!
//! One thread owns the terminal and [`App`] state. Blocking work is delegated
//! to a worker thread through [`Action`], which answers with [`Message`]s. A
//! timer thread ticks the monitor, and a signal thread converts `SIGINT`,
//! `SIGTERM`, `SIGHUP`, `SIGTSTP`, and `SIGCONT` into messages so the terminal
//! is restored on every exit and suspend path (SPEC D22, D50, AC-21).

use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

use crossterm::cursor::{Hide, Show};
use crossterm::event::{self, Event};
use crossterm::execute;
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use robin_core::catalog::FileCatalog;
use robin_core::git::{Git, GitError};
use robin_core::translator::Translator;
use robin_core::watch::{WatchHandle, Watcher};
use signal_hook::consts::{SIGCONT, SIGHUP, SIGINT, SIGSTOP, SIGTERM, SIGTSTP};
use signal_hook::iterator::Signals;
use signal_hook::low_level;

use crate::app::{Action, App, Message};
use crate::ui;

/// How often the loop checks for input when no message arrives.
const INPUT_POLL: Duration = Duration::from_millis(100);

/// How often the UI is ticked for metrics and deferred git refreshes.
const TIMER_INTERVAL: Duration = Duration::from_millis(250);

/// Everything the runtime needs beyond the state machine.
pub struct Runtime {
    app: App,
    catalog: Arc<dyn FileCatalog>,
    git: Arc<dyn Git>,
    translator: Arc<dyn Translator>,
    watcher: Arc<dyn Watcher>,
}

impl Runtime {
    /// Builds a runtime around an initialised [`App`].
    pub fn new(
        app: App,
        catalog: Arc<dyn FileCatalog>,
        git: Arc<dyn Git>,
        translator: Arc<dyn Translator>,
        watcher: Arc<dyn Watcher>,
    ) -> Self {
        Self {
            app,
            catalog,
            git,
            translator,
            watcher,
        }
    }

    /// Runs until the user quits and returns the process exit code.
    ///
    /// `q` exits 0, `Ctrl-C` exits 130, a signal follows the shell convention,
    /// and an unrecoverable terminal failure exits 1 (D50).
    pub fn run(mut self) -> i32 {
        install_panic_hook();

        let mut terminal = match enter_terminal() {
            Ok(terminal) => terminal,
            Err(error) => {
                eprintln!("robin: cannot start the terminal: {error}");
                return 1;
            }
        };

        let (message_tx, message_rx) = mpsc::channel();
        let (action_tx, action_rx) = mpsc::channel();

        let repo_root = self.app.repo_root.clone();
        let watch_root = self.app.watch_root().to_path_buf();
        let repo_watch_needed = repo_root != watch_root;

        let worker = spawn_worker(
            Arc::clone(&self.catalog),
            Arc::clone(&self.git),
            Arc::clone(&self.translator),
            Arc::clone(&self.watcher),
            repo_root.clone(),
            action_rx,
            message_tx.clone(),
        );

        let _ = action_tx.send(Action::LoadTree);
        let _ = action_tx.send(Action::StartWatch(watch_root));
        if repo_watch_needed {
            let _ = action_tx.send(Action::StartRepoWatch(repo_root));
        }
        let _ = action_tx.send(Action::RefreshGit);
        self.app.mark_initial_refreshes();

        spawn_timer(message_tx.clone());
        spawn_signals(message_tx.clone());

        let mut app = self.app;
        let code = loop {
            if let Err(error) = terminal.draw(|frame| ui::draw(frame, &mut app)) {
                eprintln!("robin: cannot draw: {error}");
                break 1;
            }

            if let Some(code) = app.quit() {
                break code;
            }

            if terminal.size().is_err() {
                // The terminal is gone (closed pane, detached pty). Stop
                // instead of redrawing into nowhere forever.
                break 1;
            }

            match event::poll(INPUT_POLL) {
                Ok(true) => match event::read() {
                    Ok(Event::Key(key)) if is_suspend_key(&key) => {
                        // Raw mode clears ISIG, so Ctrl-Z is delivered as a
                        // key rather than SIGTSTP. The signal thread still
                        // handles an external `kill -TSTP`.
                        let _ = message_tx.send(Message::Suspend);
                    }
                    Ok(Event::Key(key)) => {
                        let actions = app.on_message(Message::Key(key));
                        dispatch(&action_tx, actions);
                    }
                    Ok(Event::Resize(_, _)) => {
                        let _ = terminal.clear();
                    }
                    Ok(_) => {}
                    // A closed terminal reports readable forever; reading
                    // fails. Treat it as the unrecoverable terminal loss it
                    // is instead of spinning on the dead descriptor.
                    Err(_) => break 1,
                },
                Ok(false) => {}
                Err(_) => break 1,
            }

            match drain(&message_rx, &mut app, &action_tx) {
                Drain::Continue => {}
                Drain::Suspend => {
                    restore_terminal();
                    let _ = low_level::raise(SIGSTOP);
                    // Execution resumes here after SIGCONT.
                    match enter_terminal() {
                        Ok(fresh) => {
                            terminal = fresh;
                            let _ = terminal.clear();
                        }
                        Err(_) => break 1,
                    }
                }
                Drain::Quit(code) => break code,
                Drain::Closed => break app.quit().unwrap_or(1),
            }
        };

        restore_terminal();
        drop(action_tx);
        // The worker may be inside a bounded translation or git call. Detach it
        // so `q` is immediate; the process is about to exit and the OS reclaims
        // the threads.
        drop(worker);

        code
    }
}

enum Drain {
    Continue,
    Suspend,
    Quit(i32),
    Closed,
}

fn drain(messages: &Receiver<Message>, app: &mut App, actions: &Sender<Action>) -> Drain {
    loop {
        match messages.try_recv() {
            Ok(message) => {
                if matches!(&message, Message::Suspend) {
                    return Drain::Suspend;
                }

                let requested = app.on_message(message);
                dispatch(actions, requested);

                if let Some(code) = app.quit() {
                    return Drain::Quit(code);
                }
            }
            Err(TryRecvError::Empty) => return Drain::Continue,
            Err(TryRecvError::Disconnected) => return Drain::Closed,
        }
    }
}

fn dispatch(actions: &Sender<Action>, requested: Vec<Action>) {
    for action in requested {
        if actions.send(action).is_err() {
            break;
        }
    }
}

fn spawn_worker(
    catalog: Arc<dyn FileCatalog>,
    git: Arc<dyn Git>,
    translator: Arc<dyn Translator>,
    watcher: Arc<dyn Watcher>,
    repo_root: PathBuf,
    actions: Receiver<Action>,
    messages: Sender<Message>,
) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let mut active: Option<ActiveWatch> = None;
        let mut repo_active: Option<ActiveWatch> = None;

        while let Ok(action) = actions.recv() {
            match action {
                Action::LoadTree => {
                    if messages
                        .send(Message::Tree(catalog.list_tree(&repo_root)))
                        .is_err()
                    {
                        break;
                    }
                }
                Action::RefreshGit => {
                    if messages.send(Message::GitStatus(git.status())).is_err() {
                        break;
                    }
                    if messages.send(Message::GitLog(git.log())).is_err() {
                        break;
                    }
                }
                Action::LoadDiff(path) => {
                    // The adapter resolves the repository that contains the
                    // file, so a watched folder outside the session repository
                    // still gets its own diff (D38, D71).
                    let message = match git.diff(&path) {
                        Err(GitError::NotARepository) => Message::DiffOutside { path },
                        result => Message::Diff { path, result },
                    };
                    if messages.send(message).is_err() {
                        break;
                    }
                }
                Action::Translate {
                    generation,
                    request,
                } => {
                    let result = translator.translate(&request);
                    if messages
                        .send(Message::Translated { generation, result })
                        .is_err()
                    {
                        break;
                    }
                }
                Action::StartRepoWatch(root) => {
                    let (event_tx, event_rx) = mpsc::channel();
                    let Ok(handle) = watcher.watch(&root, event_tx) else {
                        // The 5 s poll still keeps `[1]` current; the extra
                        // watch only shortens the delay (D76).
                        continue;
                    };

                    if let Some(active) = repo_active.take() {
                        active.stop();
                    }

                    let forward = messages.clone();
                    let forwarder = thread::spawn(move || {
                        for event in event_rx {
                            if forward.send(Message::RepoWatch(event)).is_err() {
                                break;
                            }
                        }
                    });
                    repo_active = Some(ActiveWatch { handle, forwarder });
                }
                Action::StartWatch(root) => {
                    let (event_tx, event_rx) = mpsc::channel();
                    match watcher.watch(&root, event_tx) {
                        Ok(handle) => {
                            if let Some(active) = active.take() {
                                active.stop();
                            }

                            let forward = messages.clone();
                            let forwarder = thread::spawn(move || {
                                for event in event_rx {
                                    if forward.send(Message::Watch(event)).is_err() {
                                        break;
                                    }
                                }
                            });
                            active = Some(ActiveWatch { handle, forwarder });

                            if messages.send(Message::WatchRoot(root.clone())).is_err() {
                                break;
                            }
                            if messages
                                .send(Message::Watched(catalog.list_all(&root)))
                                .is_err()
                            {
                                break;
                            }
                        }
                        Err(error) => {
                            if messages
                                .send(Message::WatchFailed {
                                    message: error.to_string(),
                                })
                                .is_err()
                            {
                                break;
                            }
                        }
                    }
                }
            }
        }
    })
}

struct ActiveWatch {
    handle: Box<dyn WatchHandle>,
    forwarder: thread::JoinHandle<()>,
}

impl ActiveWatch {
    fn stop(self) {
        self.handle.stop();
        let _ = self.forwarder.join();
    }
}

fn spawn_timer(messages: Sender<Message>) {
    thread::spawn(move || {
        loop {
            thread::sleep(TIMER_INTERVAL);
            if messages.send(Message::Tick(Instant::now())).is_err() {
                break;
            }
        }
    });
}

fn spawn_signals(messages: Sender<Message>) {
    let Ok(mut signals) = Signals::new([SIGINT, SIGTERM, SIGHUP, SIGTSTP, SIGCONT]) else {
        return;
    };

    thread::spawn(move || {
        for signal in signals.forever() {
            let message = match signal {
                SIGINT => Message::Quit(130),
                SIGTERM => Message::Quit(143),
                SIGHUP => Message::Quit(129),
                SIGTSTP => Message::Suspend,
                SIGCONT => Message::Resume,
                _ => continue,
            };

            if messages.send(message).is_err() {
                break;
            }
        }
    });
}

fn enter_terminal() -> io::Result<Terminal<CrosstermBackend<io::Stdout>>> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, Hide)?;
    let backend = CrosstermBackend::new(stdout);
    Terminal::new(backend)
}

fn restore_terminal() {
    let _ = disable_raw_mode();
    let mut stdout = io::stdout();
    let _ = execute!(stdout, Show, LeaveAlternateScreen);
}

fn install_panic_hook() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        restore_terminal();
        default_hook(info);
    }));
}

/// Returns `true` when the key is `Ctrl-Z`.
fn is_suspend_key(key: &crossterm::event::KeyEvent) -> bool {
    key.code == crossterm::event::KeyCode::Char('z')
        && key
            .modifiers
            .contains(crossterm::event::KeyModifiers::CONTROL)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_treat_ctrl_z_as_the_suspend_key() {
        // Arrange
        let key = crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Char('z'),
            crossterm::event::KeyModifiers::CONTROL,
        );

        // Act / Assert
        assert!(is_suspend_key(&key));
        assert!(!is_suspend_key(&crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Char('z'),
            crossterm::event::KeyModifiers::NONE,
        )));
    }
}
