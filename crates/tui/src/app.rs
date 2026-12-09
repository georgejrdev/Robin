//! The application state machine.
//!
//! `App` owns the screen state and the three non-thread-safe ports (clipboard,
//! monitor, file probe). Everything that can block for longer than a frame —
//! listing, git, translation, diffing — is requested through [`Action`] and
//! performed by the runtime on a worker thread. The runtime feeds results back
//! as [`Message`]s, so this module stays synchronous and testable.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use robin_core::catalog::CatalogError;
use robin_core::clipboard::Clipboard;
use robin_core::config::{Engine, LanguageSlot};
use robin_core::diff::Diff;
use robin_core::files::{FileError, FileProbe, Files};
use robin_core::git::{GitError, GitLog, GitStatus};
use robin_core::language::LanguageCode;
use robin_core::monitor::{Metrics, Monitor};
use robin_core::translator::{TranslateError, TranslationRequest};
use robin_core::watch::{WatchEvent, WatchEventKind};

use crate::language_list::LanguageListState;
use crate::tree::TreeState;

/// How often the machine monitor is sampled (AC-8).
const METRIC_INTERVAL: Duration = Duration::from_secs(2);

/// How often the tree is refreshed when nothing changes (D76).
const TREE_POLL: Duration = Duration::from_secs(5);

/// How often the git panes are refreshed when nothing changes (D76).
const GIT_POLL: Duration = Duration::from_secs(2);

/// The fast path after a filesystem event, once the debounce has settled.
const EVENT_DELAY: Duration = Duration::from_millis(250);

/// How often the translator's software cursor blinks (D74).
const CURSOR_INTERVAL: Duration = Duration::from_millis(500);

/// What happened to a watched file since it was last seen (R34, D79).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ChangeMark {
    /// The file was modified.
    Modified,
    /// The file was created.
    Created,
}

/// A home-screen pane, in the order Tab visits them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pane {
    /// `[1]` repository tree.
    Tree,
    /// `[2]` watched files.
    Watched,
    /// `[3]` tools.
    Tools,
    /// `[4]` git status.
    GitStatus,
    /// `[5]` git log.
    GitLog,
}

impl Pane {
    /// Returns the pane Tab reaches next.
    pub fn next(self) -> Self {
        match self {
            Self::Tree => Self::Watched,
            Self::Watched => Self::Tools,
            Self::Tools => Self::GitStatus,
            Self::GitStatus => Self::GitLog,
            Self::GitLog => Self::Tree,
        }
    }

    /// Returns the pane Shift-Tab reaches next.
    pub fn previous(self) -> Self {
        match self {
            Self::Tree => Self::GitLog,
            Self::Watched => Self::Tree,
            Self::Tools => Self::Watched,
            Self::GitStatus => Self::Tools,
            Self::GitLog => Self::GitStatus,
        }
    }

    /// Returns the number the design binds to the pane.
    pub fn number(self) -> u8 {
        match self {
            Self::Tree => 1,
            Self::Watched => 2,
            Self::Tools => 3,
            Self::GitStatus => 4,
            Self::GitLog => 5,
        }
    }
}

/// Which surface currently owns the keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Modal {
    /// The six-pane home screen.
    Home,
    /// The translator modal.
    Translator,
    /// The diff overlay.
    Diff,
}

/// One asynchronously loaded value.
#[derive(Debug, Clone)]
pub enum LoadState<T> {
    /// The worker has not answered yet.
    Loading,
    /// The value is ready.
    Ready(T),
    /// The worker failed, with a displayable cause and next action.
    Failed(String),
}

impl<T> LoadState<T> {
    /// Returns the value when it is ready.
    pub fn ready(&self) -> Option<&T> {
        match self {
            Self::Ready(value) => Some(value),
            Self::Loading | Self::Failed(_) => None,
        }
    }
}

/// The translator result panel.
#[derive(Debug, Clone)]
pub enum Output {
    /// Nothing has been translated yet.
    Idle,
    /// A worker is translating.
    Working,
    /// The sanitised translation.
    Done(String),
    /// A named failure state (R15).
    Failed(TranslateError),
}

/// The diff overlay's state.
#[derive(Debug, Clone)]
pub enum DiffState {
    /// `git diff` is running.
    Loading {
        /// The file being shown.
        path: PathBuf,
    },
    /// A parsed diff.
    Ready {
        /// The file being shown.
        path: PathBuf,
        /// The parsed hunks.
        diff: Diff,
    },
    /// The file has no staged or unstaged change.
    Empty {
        /// The file being shown.
        path: PathBuf,
    },
    /// The probe found a NUL byte in the first 8 KiB.
    NotText {
        /// The file being shown.
        path: PathBuf,
    },
    /// The file is above the 2 MiB cap.
    TooLarge {
        /// The file being shown.
        path: PathBuf,
    },
    /// The file is outside the repository, so git has no diff for it.
    OutsideRepo {
        /// The file being shown.
        path: PathBuf,
    },
    /// Git or the filesystem failed.
    Failed {
        /// The file being shown.
        path: PathBuf,
        /// A displayable cause.
        message: String,
    },
}

impl DiffState {
    /// Returns the file the overlay is about.
    pub fn path(&self) -> &Path {
        match self {
            Self::Loading { path }
            | Self::Ready { path, .. }
            | Self::Empty { path }
            | Self::NotText { path }
            | Self::TooLarge { path }
            | Self::OutsideRepo { path }
            | Self::Failed { path, .. } => path,
        }
    }
}

/// A one-line text prompt, used by `[A]` in `[2]` (R4).
#[derive(Debug, Clone)]
pub struct Prompt {
    /// What the prompt asks for.
    pub label: String,
    /// What the user has typed.
    pub buffer: String,
}

/// The translator modal's state.
#[derive(Debug, Clone)]
pub struct TranslatorState {
    /// The text to translate; paste replaces it (D35).
    pub input: String,
    /// The result panel.
    pub output: Output,
    /// The open language list, if any.
    pub list: Option<LanguageListState>,
    /// Increments on every request so stale answers can be dropped.
    pub generation: u64,
    /// A clipboard or copy status shown under the output.
    pub message: Option<String>,
    /// Whether the software cursor is in its visible half of the blink (D74).
    pub(crate) cursor_on: bool,
    /// When the cursor last changed phase.
    cursor_toggled: Option<Instant>,
}

impl Default for TranslatorState {
    fn default() -> Self {
        Self {
            input: String::new(),
            output: Output::Idle,
            list: None,
            generation: 0,
            message: None,
            cursor_on: true,
            cursor_toggled: None,
        }
    }
}

/// Static facts decided before the first frame.
#[derive(Debug, Clone)]
pub struct Session {
    /// The repository root, or the working directory when it is not a repository.
    pub repo_root: PathBuf,
    /// The folder `[2]` watches.
    pub watch_root: PathBuf,
    /// Whether a repository was found.
    pub in_repo: bool,
    /// The configured engine, shown in the modal (R16).
    pub engine: Engine,
    /// The session source language.
    pub source: LanguageCode,
    /// The session target language.
    pub target: LanguageCode,
    /// Configuration warnings, shown in `[3]` (AC-28).
    pub warnings: Vec<String>,
}

/// A side effect the runtime must perform off the UI thread.
#[derive(Debug)]
pub enum Action {
    /// List the repository tree for `[1]`.
    LoadTree,
    /// Ask `git` for the diff of one absolute path.
    LoadDiff(PathBuf),
    /// Run a translation.
    Translate {
        /// The request generation.
        generation: u64,
        /// The request itself.
        request: TranslationRequest,
    },
    /// Stop the current watch and start one on this folder.
    StartWatch(PathBuf),
    /// Start a second watch over the repository root for `[1]` (R31).
    StartRepoWatch(PathBuf),
    /// Re-read the git status and log.
    RefreshGit,
}

/// A result delivered by a worker, the timer, or the input thread.
#[derive(Debug)]
pub enum Message {
    /// A key press from crossterm.
    Key(KeyEvent),
    /// The periodic timer.
    Tick(Instant),
    /// A debounced filesystem change under the watched root.
    Watch(WatchEvent),
    /// A debounced filesystem change under the repository root (R31).
    RepoWatch(WatchEvent),
    /// The repository tree was listed.
    Tree(Result<Vec<PathBuf>, CatalogError>),
    /// The watched folder was listed.
    Watched(Result<Vec<PathBuf>, CatalogError>),
    /// A watch was established on this folder.
    WatchRoot(PathBuf),
    /// A watch could not be established; the previous one, if any, still runs.
    WatchFailed {
        /// A displayable cause.
        message: String,
    },
    /// Git status finished.
    GitStatus(Result<GitStatus, GitError>),
    /// Git log finished.
    GitLog(Result<GitLog, GitError>),
    /// A diff finished.
    Diff {
        /// The file the diff belongs to.
        path: PathBuf,
        /// The parsed diff or a named failure.
        result: Result<Diff, GitError>,
    },
    /// The selected file is outside the repository.
    DiffOutside {
        /// The file that was selected.
        path: PathBuf,
    },
    /// A translation finished.
    Translated {
        /// The generation the answer belongs to.
        generation: u64,
        /// The translation or a named failure.
        result: Result<robin_core::translator::Translation, TranslateError>,
    },
    /// The terminal was resized.
    Resize,
    /// `Ctrl-Z` asked the runtime to suspend.
    Suspend,
    /// `SIGCONT` resumed the process.
    Resume,
    /// A signal asked the process to stop.
    Quit(i32),
}

/// The complete UI state.
pub struct App {
    pub(crate) repo_root: PathBuf,
    pub(crate) watch_root: PathBuf,
    pub(crate) in_repo: bool,
    pub(crate) engine: Engine,
    pub(crate) source: LanguageCode,
    pub(crate) target: LanguageCode,
    pub(crate) warnings: Vec<String>,

    pub(crate) focus: Pane,
    pub(crate) modal: Modal,
    quit: Option<i32>,

    pub(crate) tree: LoadState<TreeState>,
    pub(crate) watched: Vec<PathBuf>,
    pub(crate) watched_state: LoadState<()>,
    pub(crate) watched_selected: usize,
    pub(crate) watched_offset: usize,
    pub(crate) watched_changes: BTreeMap<PathBuf, ChangeMark>,

    pub(crate) git_status: LoadState<GitStatus>,
    pub(crate) git_log: LoadState<GitLog>,
    pub(crate) status_offset: usize,
    pub(crate) log_offset: usize,

    pub(crate) metrics: Option<Metrics>,
    pub(crate) metrics_error: Option<String>,
    last_metrics: Option<Instant>,
    tree_dirty: bool,
    tree_refreshing: bool,
    last_tree_refresh: Option<Instant>,
    git_dirty: bool,
    git_refreshing: bool,
    last_git_refresh: Option<Instant>,

    pub(crate) translator: TranslatorState,
    pub(crate) list_viewport: usize,
    pub(crate) diff: Option<DiffState>,
    pub(crate) diff_offset: usize,
    pub(crate) prompt: Option<Prompt>,
    pub(crate) status: Option<String>,

    files: Box<dyn Files>,
    clipboard: Box<dyn Clipboard>,
    monitor: Box<dyn Monitor>,
}

impl App {
    /// Builds the initial state from the static session facts.
    pub fn new(
        session: Session,
        files: Box<dyn Files>,
        clipboard: Box<dyn Clipboard>,
        monitor: Box<dyn Monitor>,
    ) -> Self {
        Self {
            repo_root: session.repo_root,
            watch_root: session.watch_root,
            in_repo: session.in_repo,
            engine: session.engine,
            source: session.source,
            target: session.target,
            warnings: session.warnings,
            focus: Pane::Tree,
            modal: Modal::Home,
            quit: None,
            tree: LoadState::Loading,
            watched: Vec::new(),
            watched_state: LoadState::Loading,
            watched_selected: 0,
            watched_offset: 0,
            watched_changes: BTreeMap::new(),
            git_status: LoadState::Loading,
            git_log: LoadState::Loading,
            status_offset: 0,
            log_offset: 0,
            metrics: None,
            metrics_error: None,
            last_metrics: None,
            tree_dirty: false,
            tree_refreshing: false,
            last_tree_refresh: Some(Instant::now()),
            git_dirty: false,
            git_refreshing: false,
            last_git_refresh: Some(Instant::now()),
            translator: TranslatorState::default(),
            list_viewport: 10,
            diff: None,
            diff_offset: 0,
            prompt: None,
            status: None,
            files,
            clipboard,
            monitor,
        }
    }

    /// Returns the exit code once the user has asked to quit.
    pub fn quit(&self) -> Option<i32> {
        self.quit
    }

    /// Returns the focused pane.
    pub fn focus(&self) -> Pane {
        self.focus
    }

    /// Returns the active surface.
    pub fn modal(&self) -> Modal {
        self.modal
    }

    /// Returns the folder `[2]` watches.
    pub fn watch_root(&self) -> &Path {
        &self.watch_root
    }

    /// Records a successfully established watch root.
    pub fn set_watch_root(&mut self, root: PathBuf) {
        self.watch_root = root;
        self.watched.clear();
        self.watched_state = LoadState::Loading;
        self.watched_selected = 0;
        self.watched_offset = 0;
        self.watched_changes.clear();
        self.status = None;
    }

    /// Records the initial watch failure.
    pub fn watch_failed_initial(&mut self, message: String) {
        self.watched_state = LoadState::Failed(message);
    }

    /// Records a refused re-point, keeping the previous watch.
    pub fn watch_repoint_failed(&mut self, message: String) {
        self.status = Some(message);
    }

    /// Returns the number of filtered list rows the renderer last saw.
    pub fn set_list_viewport(&mut self, viewport: usize) {
        self.list_viewport = viewport;
    }

    /// Applies one message and returns every side effect it requests.
    pub fn on_message(&mut self, message: Message) -> Vec<Action> {
        match message {
            Message::Key(key) => self.on_key(key),
            Message::Tick(now) => self.on_tick(now),
            Message::Watch(event) => self.on_watch(event),
            Message::RepoWatch(event) => {
                self.mark_dirty(event.path());
                Vec::new()
            }
            Message::Tree(result) => {
                self.tree_refreshing = false;
                match result {
                    Ok(files) => self.on_tree(&files),
                    Err(error) => self.on_tree_error(error),
                }
                Vec::new()
            }
            Message::WatchRoot(root) => {
                self.set_watch_root(root);
                Vec::new()
            }
            Message::WatchFailed { message } => {
                if matches!(&self.watched_state, LoadState::Loading) {
                    self.watch_failed_initial(message);
                } else {
                    self.watch_repoint_failed(message);
                }
                Vec::new()
            }
            Message::Watched(result) => {
                match result {
                    Ok(files) => {
                        self.watched = files;
                        self.watched_state = LoadState::Ready(());
                        self.watched_selected = 0;
                        self.watched_offset = 0;
                    }
                    Err(error) => self.watched_state = LoadState::Failed(error.to_string()),
                }
                Vec::new()
            }
            Message::GitStatus(result) => {
                refresh(&mut self.git_status, result, &mut self.status);
                Vec::new()
            }
            Message::GitLog(result) => {
                self.git_refreshing = false;
                refresh(&mut self.git_log, result, &mut self.status);
                Vec::new()
            }
            Message::Diff { path, result } => self.on_diff(path, result),
            Message::DiffOutside { path } => {
                if self.is_current_diff(&path) {
                    self.diff = Some(DiffState::OutsideRepo { path });
                }
                Vec::new()
            }
            Message::Translated { generation, result } => {
                if generation == self.translator.generation {
                    self.translator.output = match result {
                        Ok(translation) => Output::Done(translation.text().to_owned()),
                        Err(error) => Output::Failed(error),
                    };
                }
                Vec::new()
            }
            Message::Resize | Message::Suspend | Message::Resume => Vec::new(),
            Message::Quit(code) => {
                self.quit = Some(code);
                Vec::new()
            }
        }
    }

    fn on_key(&mut self, key: KeyEvent) -> Vec<Action> {
        if key.kind == KeyEventKind::Release {
            return Vec::new();
        }

        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            self.quit = Some(130);
            return Vec::new();
        }

        match self.modal {
            Modal::Home => self.on_home_key(key),
            Modal::Translator => self.on_translator_key(key),
            Modal::Diff => self.on_diff_key(key),
        }
    }

    fn on_home_key(&mut self, key: KeyEvent) -> Vec<Action> {
        if self.prompt.is_some() {
            return self.on_prompt_key(key);
        }

        if key.modifiers.is_empty() || key.modifiers == KeyModifiers::SHIFT {
            match key.code {
                KeyCode::Char('q') => {
                    self.quit = Some(0);
                    return Vec::new();
                }
                KeyCode::Char('1') => self.focus = Pane::Tree,
                KeyCode::Char('2') => self.focus = Pane::Watched,
                KeyCode::Char('3') => self.focus = Pane::Tools,
                KeyCode::Char('4') => self.focus = Pane::GitStatus,
                KeyCode::Char('5') => self.focus = Pane::GitLog,
                KeyCode::Char('a') | KeyCode::Char('A') => return self.pane_action(),
                KeyCode::Char('d') | KeyCode::Char('D') => return self.open_selected_diff(),
                KeyCode::Char('j') => return self.move_focused(1),
                KeyCode::Char('k') => return self.move_focused(-1),
                _ => {}
            }
        }

        match key.code {
            KeyCode::Tab => self.focus = self.focus.next(),
            KeyCode::BackTab => self.focus = self.focus.previous(),
            KeyCode::Up => return self.move_focused(-1),
            KeyCode::Down => return self.move_focused(1),
            KeyCode::Left => return self.collapse_focused(),
            KeyCode::Right => return self.expand_focused(),
            KeyCode::Home => return self.move_to_edge(false),
            KeyCode::End => return self.move_to_edge(true),
            KeyCode::PageUp => return self.page_focused(-1),
            KeyCode::PageDown => return self.page_focused(1),
            KeyCode::Enter => return self.activate_focused(),
            KeyCode::Esc => self.status = None,
            _ => {}
        }

        Vec::new()
    }

    fn on_prompt_key(&mut self, key: KeyEvent) -> Vec<Action> {
        let Some(prompt) = self.prompt.as_mut() else {
            return Vec::new();
        };

        match key.code {
            KeyCode::Esc => {
                self.prompt = None;
                self.status = Some("folder change cancelled".to_owned());
            }
            KeyCode::Enter => {
                let raw = prompt.buffer.trim().to_owned();
                self.prompt = None;
                if raw.is_empty() {
                    self.status = Some("a folder path is required".to_owned());
                    return Vec::new();
                }

                let home = std::env::var_os("HOME").map(PathBuf::from);
                let path =
                    robin_core::config::resolve_watch_path(&raw, &self.repo_root, home.as_deref());
                return vec![Action::StartWatch(path)];
            }
            KeyCode::Backspace => {
                prompt.buffer.pop();
            }
            KeyCode::Char(character)
                if !key.modifiers.contains(KeyModifiers::CONTROL)
                    && !key.modifiers.contains(KeyModifiers::ALT) =>
            {
                prompt.buffer.push(character);
            }
            _ => {}
        }

        Vec::new()
    }

    fn pane_action(&mut self) -> Vec<Action> {
        match self.focus {
            Pane::Watched => {
                self.prompt = Some(Prompt {
                    label: "New watched folder (path relative to the repository root)".to_owned(),
                    buffer: String::new(),
                });
                Vec::new()
            }
            Pane::Tools => {
                self.open_translator();
                Vec::new()
            }
            _ => Vec::new(),
        }
    }

    fn open_translator(&mut self) {
        self.modal = Modal::Translator;
        self.translator.list = None;
        self.status = None;
    }

    fn move_focused(&mut self, delta: isize) -> Vec<Action> {
        match self.focus {
            Pane::Tree => {
                if let LoadState::Ready(tree) = &mut self.tree {
                    tree.move_cursor(delta);
                }
            }
            Pane::Watched => {
                if !self.watched.is_empty() {
                    let last = self.watched.len() - 1;
                    self.watched_selected = if delta.is_negative() {
                        self.watched_selected.saturating_sub(delta.unsigned_abs())
                    } else {
                        (self.watched_selected + delta as usize).min(last)
                    };
                    self.clear_selected_mark();
                }
            }
            Pane::GitStatus => {
                let lines = self.git_status.ready().map_or(0, |s| s.entries().len() + 1);
                self.status_offset = clamp_scroll(self.status_offset, delta, lines);
            }
            Pane::GitLog => {
                let lines = self.git_log.ready().map_or(0, |log| log.entries().len());
                self.log_offset = clamp_scroll(self.log_offset, delta, lines);
            }
            Pane::Tools => {}
        }

        Vec::new()
    }

    fn page_focused(&mut self, pages: isize) -> Vec<Action> {
        let step = self.list_viewport.max(1) as isize;
        self.move_focused(pages.saturating_mul(step))
    }

    fn move_to_edge(&mut self, end: bool) -> Vec<Action> {
        match self.focus {
            Pane::Tree => {
                if let LoadState::Ready(tree) = &mut self.tree {
                    tree.move_to(end);
                }
            }
            Pane::Watched => {
                if !self.watched.is_empty() {
                    self.watched_selected = if end { self.watched.len() - 1 } else { 0 };
                    self.clear_selected_mark();
                }
            }
            Pane::GitStatus => self.status_offset = if end { usize::MAX } else { 0 },
            Pane::GitLog => self.log_offset = if end { usize::MAX } else { 0 },
            Pane::Tools => {}
        }

        Vec::new()
    }

    fn collapse_focused(&mut self) -> Vec<Action> {
        if self.focus == Pane::Tree
            && let LoadState::Ready(tree) = &mut self.tree
            && tree.selected_is_dir()
            && !tree.is_collapsed()
        {
            tree.toggle(&self.repo_root);
        }
        Vec::new()
    }

    fn expand_focused(&mut self) -> Vec<Action> {
        if self.focus == Pane::Tree
            && let LoadState::Ready(tree) = &mut self.tree
            && tree.selected_is_dir()
            && tree.is_collapsed()
        {
            tree.toggle(&self.repo_root);
        }
        Vec::new()
    }

    fn activate_focused(&mut self) -> Vec<Action> {
        match self.focus {
            Pane::Tree => {
                let Some(tree) = self.tree.ready() else {
                    return Vec::new();
                };
                if tree.selected_is_dir() {
                    if let LoadState::Ready(tree) = &mut self.tree {
                        tree.toggle(&self.repo_root);
                    }
                    return Vec::new();
                }

                tree.selected_path()
                    .map(Path::to_path_buf)
                    .map_or_else(Vec::new, |path| self.open_diff(path))
            }
            Pane::Watched => self.open_selected_diff(),
            Pane::Tools => {
                self.open_translator();
                Vec::new()
            }
            Pane::GitStatus | Pane::GitLog => Vec::new(),
        }
    }

    fn open_selected_diff(&mut self) -> Vec<Action> {
        match self.focus {
            Pane::Tree => self
                .tree
                .ready()
                .and_then(TreeState::selected_path)
                .filter(|path| !path.is_dir())
                .map(Path::to_path_buf)
                .map_or_else(Vec::new, |path| self.open_diff(path)),
            Pane::Watched => self
                .watched
                .get(self.watched_selected)
                .cloned()
                .map_or_else(Vec::new, |path| {
                    self.watched_changes.remove(&path);
                    self.open_diff(path)
                }),
            _ => Vec::new(),
        }
    }

    fn open_diff(&mut self, path: PathBuf) -> Vec<Action> {
        match self.files.probe(&path) {
            Ok(FileProbe::Text) => {
                self.diff = Some(DiffState::Loading { path: path.clone() });
                self.diff_offset = 0;
                self.modal = Modal::Diff;
                vec![Action::LoadDiff(path)]
            }
            Ok(FileProbe::Binary) => {
                self.diff = Some(DiffState::NotText { path });
                self.diff_offset = 0;
                self.modal = Modal::Diff;
                Vec::new()
            }
            Ok(FileProbe::TooLarge) => {
                self.diff = Some(DiffState::TooLarge { path });
                self.diff_offset = 0;
                self.modal = Modal::Diff;
                Vec::new()
            }
            Err(FileError::NotAFile) => {
                self.status = Some("that row is not a file".to_owned());
                Vec::new()
            }
            Err(FileError::Unreadable { message }) => {
                self.diff = Some(DiffState::Failed { path, message });
                self.diff_offset = 0;
                self.modal = Modal::Diff;
                Vec::new()
            }
        }
    }

    fn on_diff_key(&mut self, key: KeyEvent) -> Vec<Action> {
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => {
                self.modal = Modal::Home;
                self.diff = None;
                self.diff_offset = 0;
            }
            KeyCode::Up | KeyCode::Char('k') => {
                self.diff_offset = self.diff_offset.saturating_sub(1);
            }
            KeyCode::Down | KeyCode::Char('j') => {
                self.diff_offset = self.diff_offset.saturating_add(1)
            }
            KeyCode::PageUp => self.diff_offset = self.diff_offset.saturating_sub(10),
            KeyCode::PageDown => self.diff_offset = self.diff_offset.saturating_add(10),
            KeyCode::Home => self.diff_offset = 0,
            KeyCode::End => self.diff_offset = usize::MAX,
            _ => {}
        }

        Vec::new()
    }

    fn on_translator_key(&mut self, key: KeyEvent) -> Vec<Action> {
        if self.translator.list.is_some() {
            return self.on_language_list_key(key);
        }

        if key.modifiers.is_empty() || key.modifiers == KeyModifiers::SHIFT {
            match key.code {
                KeyCode::Esc => {
                    self.modal = Modal::Home;
                    self.translator.list = None;
                    return Vec::new();
                }
                KeyCode::Enter => return self.translate(),
                KeyCode::Backspace => {
                    self.translator.input.pop();
                    return Vec::new();
                }
                KeyCode::Char(character) => {
                    // Plain letters always type: the modal is a text field, and
                    // a sentence can start with `V`, `Y`, `S`, or `T`. Every
                    // action is a chord, handled below (D84, AC-9).
                    self.translator.input.push(character);
                    return Vec::new();
                }
                _ => {}
            }
        }

        if key.code == KeyCode::Char('u') && key.modifiers.contains(KeyModifiers::CONTROL) {
            self.translator.input.clear();
            return Vec::new();
        }

        match key.code {
            KeyCode::Char(character)
                if key.modifiers.contains(KeyModifiers::ALT)
                    || key.modifiers.contains(KeyModifiers::CONTROL) =>
            {
                let alt = key.modifiers.contains(KeyModifiers::ALT);
                match character.to_ascii_lowercase() {
                    'v' => self.paste(),
                    'y' => self.copy(),
                    's' if alt => {
                        self.open_language_list(LanguageSlot::Source);
                        Vec::new()
                    }
                    't' if alt => {
                        self.open_language_list(LanguageSlot::Target);
                        Vec::new()
                    }
                    _ => Vec::new(),
                }
            }
            _ => Vec::new(),
        }
    }

    fn open_language_list(&mut self, slot: LanguageSlot) {
        let current = match slot {
            LanguageSlot::Source => &self.source,
            LanguageSlot::Target => &self.target,
        };
        self.translator.list = Some(LanguageListState::new(slot, current));
        self.translator.message = None;
    }

    fn on_language_list_key(&mut self, key: KeyEvent) -> Vec<Action> {
        let Some(mut list) = self.translator.list.take() else {
            return Vec::new();
        };

        let viewport = self.list_viewport;
        let mut accepted = None;
        let mut close = false;

        match key.code {
            KeyCode::Esc => close = true,
            KeyCode::Enter => {
                accepted = list
                    .selected_language()
                    .map(|language| language.code().clone())
            }
            KeyCode::Backspace => list.pop_filter(),
            KeyCode::Delete => list.clear_filter(),
            KeyCode::Up => list.move_by(-1),
            KeyCode::Down => list.move_by(1),
            KeyCode::Home => list.to_start(),
            KeyCode::End => list.to_end(),
            KeyCode::PageUp => list.page(-1, viewport),
            KeyCode::PageDown => list.page(1, viewport),
            KeyCode::Char('k') if key.modifiers.contains(KeyModifiers::CONTROL) => list.move_by(-1),
            KeyCode::Char('j') if key.modifiers.contains(KeyModifiers::CONTROL) => list.move_by(1),
            KeyCode::Char('p') if key.modifiers.contains(KeyModifiers::CONTROL) => list.move_by(-1),
            KeyCode::Char('n') if key.modifiers.contains(KeyModifiers::CONTROL) => list.move_by(1),
            KeyCode::Char(character)
                if !key.modifiers.contains(KeyModifiers::CONTROL)
                    && !key.modifiers.contains(KeyModifiers::ALT) =>
            {
                list.push_filter(character);
            }
            _ => {}
        }

        if let Some(code) = accepted {
            match list.slot() {
                LanguageSlot::Source => self.source = code,
                LanguageSlot::Target => self.target = code,
            }
            close = true;
        }

        if !close {
            self.translator.list = Some(list);
        }

        Vec::new()
    }

    fn paste(&mut self) -> Vec<Action> {
        match self.clipboard.read() {
            Ok(text) => {
                self.translator.input = text;
                self.translator.output = Output::Idle;
                self.translator.message = None;
                self.translate()
            }
            Err(error) => {
                self.translator.message = Some(error.to_string());
                Vec::new()
            }
        }
    }

    fn copy(&mut self) -> Vec<Action> {
        match &self.translator.output {
            Output::Done(text) => match self.clipboard.write(text) {
                Ok(()) => self.translator.message = Some("Copied the result.".to_owned()),
                Err(error) => self.translator.message = Some(error.to_string()),
            },
            _ => self.translator.message = Some("there is no result to copy yet".to_owned()),
        }

        Vec::new()
    }

    fn translate(&mut self) -> Vec<Action> {
        if self.translator.input.trim().is_empty() {
            self.translator.output = Output::Failed(TranslateError::EmptyInput);
            return Vec::new();
        }

        self.translator.generation = self.translator.generation.wrapping_add(1);
        self.translator.output = Output::Working;
        self.translator.message = None;

        let request = TranslationRequest::new(
            self.translator.input.clone(),
            self.source.clone(),
            self.target.clone(),
        );

        vec![Action::Translate {
            generation: self.translator.generation,
            request,
        }]
    }

    fn on_diff(&mut self, path: PathBuf, result: Result<Diff, GitError>) -> Vec<Action> {
        if !self.is_current_diff(&path) {
            return Vec::new();
        }

        self.diff = Some(match result {
            Ok(diff) if diff.is_empty() => DiffState::Empty { path },
            Ok(diff) => DiffState::Ready { path, diff },
            Err(GitError::TooLarge) => DiffState::TooLarge { path },
            Err(error) => DiffState::Failed {
                path,
                message: error.to_string(),
            },
        });

        Vec::new()
    }

    fn is_current_diff(&self, path: &Path) -> bool {
        self.diff.as_ref().is_some_and(|state| state.path() == path)
    }

    fn on_watch(&mut self, event: WatchEvent) -> Vec<Action> {
        self.mark_dirty(event.path());

        if !event.path().starts_with(&self.watch_root) {
            return Vec::new();
        }

        let path = event.path().to_path_buf();
        let selected = self.watched.get(self.watched_selected).cloned();

        match event.kind() {
            WatchEventKind::Removed => {
                self.watched.retain(|candidate| candidate != &path);
                self.watched_changes.remove(&path);
            }
            WatchEventKind::Created | WatchEventKind::Modified => match self.files.probe(&path) {
                Ok(_) | Err(FileError::Unreadable { .. }) => {
                    self.watched.retain(|candidate| candidate != &path);
                    self.watched.insert(0, path.clone());
                    self.mark_change(&path, event.kind());
                }
                Err(FileError::NotAFile) => return Vec::new(),
            },
        }

        if let Some(selected) = selected {
            self.watched_selected = self
                .watched
                .iter()
                .position(|candidate| candidate == &selected)
                .unwrap_or(0);
        } else {
            self.watched_selected = 0;
        }
        self.watched_selected = self
            .watched_selected
            .min(self.watched.len().saturating_sub(1));

        Vec::new()
    }

    /// Marks the loads the runtime queues at startup as in flight (R33).
    ///
    /// The first frame is drawn before the worker answers, so without this a
    /// filesystem event in the first 250 ms would queue a second walk or git
    /// run on top of the one already running.
    pub(crate) fn mark_initial_refreshes(&mut self) {
        self.tree_refreshing = true;
        self.git_refreshing = true;
    }

    /// Marks the panes a filesystem event may have invalidated (D76).
    fn mark_dirty(&mut self, path: &Path) {
        if path.starts_with(&self.repo_root) {
            self.tree_dirty = true;
        }
        self.git_dirty = true;
    }

    /// Records what happened to a watched file (R34, D79).
    fn mark_change(&mut self, path: &Path, kind: WatchEventKind) {
        match kind {
            WatchEventKind::Created => {
                self.watched_changes
                    .insert(path.to_path_buf(), ChangeMark::Created);
            }
            // A creation keeps its marker: `N` is the more useful fact.
            WatchEventKind::Modified => {
                self.watched_changes
                    .entry(path.to_path_buf())
                    .or_insert(ChangeMark::Modified);
            }
            WatchEventKind::Removed => {
                self.watched_changes.remove(path);
            }
        }
    }

    /// Clears the mark of the row the cursor is on (D79).
    fn clear_selected_mark(&mut self) {
        if self.focus != Pane::Watched {
            return;
        }
        if let Some(path) = self.watched.get(self.watched_selected).cloned() {
            self.watched_changes.remove(&path);
        }
    }

    fn on_tree(&mut self, files: &[PathBuf]) {
        match &mut self.tree {
            LoadState::Ready(tree) => tree.reload(&self.repo_root, files),
            _ => self.tree = LoadState::Ready(TreeState::new(&self.repo_root, files)),
        }
    }

    fn on_tree_error(&mut self, error: CatalogError) {
        if self.tree.ready().is_some() {
            self.status = Some(error.to_string());
            return;
        }
        self.tree = LoadState::Failed(error.to_string());
    }

    fn on_tick(&mut self, now: Instant) -> Vec<Action> {
        let mut actions = Vec::new();

        if self
            .last_metrics
            .is_none_or(|last| now.saturating_duration_since(last) >= METRIC_INTERVAL)
        {
            match self.monitor.sample() {
                Ok(metrics) => {
                    self.metrics = Some(metrics);
                    self.metrics_error = None;
                }
                Err(error) => self.metrics_error = Some(error.to_string()),
            }
            self.last_metrics = Some(now);
        }

        self.blink_cursor(now);

        if !self.tree_refreshing && self.tree_due(now) {
            self.tree_dirty = false;
            self.tree_refreshing = true;
            self.last_tree_refresh = Some(now);
            actions.push(Action::LoadTree);
        }

        if !self.git_refreshing && self.git_due(now) {
            self.git_dirty = false;
            self.git_refreshing = true;
            self.last_git_refresh = Some(now);
            actions.push(Action::RefreshGit);
        }

        actions
    }

    /// Returns whether a tree walk is due now (D76).
    fn tree_due(&self, now: Instant) -> bool {
        let elapsed = self.since(self.last_tree_refresh, now);
        elapsed >= TREE_POLL || (self.tree_dirty && elapsed >= EVENT_DELAY)
    }

    /// Returns whether a git refresh is due now (D76).
    fn git_due(&self, now: Instant) -> bool {
        let elapsed = self.since(self.last_git_refresh, now);
        elapsed >= GIT_POLL || (self.git_dirty && elapsed >= EVENT_DELAY)
    }

    fn since(&self, last: Option<Instant>, now: Instant) -> Duration {
        last.map_or(Duration::MAX, |last| now.saturating_duration_since(last))
    }

    /// Flips the translator's software cursor every 500 ms (D74).
    fn blink_cursor(&mut self, now: Instant) {
        if let Some(last) = self.translator.cursor_toggled
            && now.saturating_duration_since(last) < CURSOR_INTERVAL
        {
            return;
        }

        self.translator.cursor_on = !self.translator.cursor_on;
        self.translator.cursor_toggled = Some(now);
    }
}

/// Applies a git refresh, keeping the last good content on failure (R33).
///
/// A pane that already shows data keeps it and reports the cause in the
/// status line; only a pane that never loaded becomes `Failed`.
fn refresh<T>(state: &mut LoadState<T>, result: Result<T, GitError>, status: &mut Option<String>) {
    match result {
        Ok(value) => *state = LoadState::Ready(value),
        Err(error) if state.ready().is_some() => *status = Some(error.to_string()),
        Err(error) => *state = LoadState::Failed(error.to_string()),
    }
}

fn clamp_scroll(current: usize, delta: isize, lines: usize) -> usize {
    if delta.is_negative() {
        current.saturating_sub(delta.unsigned_abs())
    } else {
        current
            .saturating_add(delta as usize)
            .min(lines.saturating_sub(1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use robin_core::clipboard::ClipboardError;
    use robin_core::config::LanguageSlot;
    use robin_core::monitor::{Gpu, MonitorError};
    use robin_core::translator::Translation;
    use std::sync::Mutex;

    #[derive(Default)]
    struct FakeFiles {
        probes: Mutex<Vec<(PathBuf, FileProbe)>>,
    }

    impl FakeFiles {
        fn text() -> Self {
            Self::default()
        }

        fn binary() -> Self {
            let files = Self::default();
            files
                .probes
                .lock()
                .expect("the lock is usable")
                .push((PathBuf::from("/repo/image.png"), FileProbe::Binary));
            files
        }
    }

    impl Files for FakeFiles {
        fn probe(&self, path: &Path) -> Result<FileProbe, FileError> {
            let probes = self.probes.lock().expect("the lock is usable");
            Ok(probes
                .iter()
                .find(|(candidate, _)| candidate == path)
                .map(|(_, probe)| *probe)
                .unwrap_or(FileProbe::Text))
        }
    }

    #[derive(Default)]
    struct FakeClipboard {
        content: Mutex<String>,
        written: Mutex<Vec<String>>,
    }

    impl Clipboard for FakeClipboard {
        fn read(&self) -> Result<String, ClipboardError> {
            Ok(self.content.lock().expect("the lock is usable").clone())
        }

        fn write(&self, text: &str) -> Result<(), ClipboardError> {
            self.written
                .lock()
                .expect("the lock is usable")
                .push(text.to_owned());
            Ok(())
        }
    }

    struct FakeMonitor;

    impl Monitor for FakeMonitor {
        fn sample(&self) -> Result<Metrics, MonitorError> {
            Ok(Metrics {
                cpu_percent: 12.0,
                memory_used: 1024,
                memory_total: 4096,
                gpu: Gpu::Unavailable,
            })
        }
    }

    fn session() -> Session {
        let source = robin_core::language::find("en")
            .expect("en exists")
            .code()
            .clone();
        let target = robin_core::language::find("pt-BR")
            .expect("pt-BR exists")
            .code()
            .clone();
        Session {
            repo_root: PathBuf::from("/repo"),
            watch_root: PathBuf::from("/repo"),
            in_repo: true,
            engine: Engine::default(),
            source,
            target,
            warnings: Vec::new(),
        }
    }

    fn app() -> App {
        App::new(
            session(),
            Box::new(FakeFiles::text()),
            Box::new(FakeClipboard::default()),
            Box::new(FakeMonitor),
        )
    }

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn chord(code: KeyCode, modifiers: KeyModifiers) -> KeyEvent {
        KeyEvent::new(code, modifiers)
    }

    #[test]
    fn should_quit_zero_when_q_is_pressed() {
        // Arrange
        let mut app = app();

        // Act
        app.on_message(Message::Key(key(KeyCode::Char('q'))));

        // Assert
        assert_eq!(app.quit(), Some(0));
    }

    #[test]
    fn should_quit_130_when_ctrl_c_is_pressed() {
        // Arrange
        let mut app = app();

        // Act
        app.on_message(Message::Key(chord(
            KeyCode::Char('c'),
            KeyModifiers::CONTROL,
        )));

        // Assert
        assert_eq!(app.quit(), Some(130));
    }

    #[test]
    fn should_cycle_focus_when_tab_is_pressed() {
        // Arrange
        let mut app = app();

        // Act
        app.on_message(Message::Key(key(KeyCode::Tab)));

        // Assert
        assert_eq!(app.focus(), Pane::Watched);
    }

    #[test]
    fn should_focus_the_numbered_pane_when_a_number_is_pressed() {
        // Arrange
        let mut app = app();

        // Act
        app.on_message(Message::Key(key(KeyCode::Char('4'))));

        // Assert
        assert_eq!(app.focus(), Pane::GitStatus);
    }

    #[test]
    fn should_open_the_translator_from_the_tools_pane() {
        // Arrange
        let mut app = app();
        app.focus = Pane::Tools;

        // Act
        app.on_message(Message::Key(key(KeyCode::Char('a'))));

        // Assert
        assert_eq!(app.modal(), Modal::Translator);
    }

    #[test]
    fn should_open_the_folder_prompt_from_the_watched_pane() {
        // Arrange
        let mut app = app();
        app.focus = Pane::Watched;

        // Act
        app.on_message(Message::Key(key(KeyCode::Char('a'))));

        // Assert
        assert!(app.prompt.is_some());
    }

    #[test]
    fn should_request_a_watch_when_the_prompt_is_submitted() {
        // Arrange
        let mut app = app();
        app.focus = Pane::Watched;
        app.prompt = Some(Prompt {
            label: "folder".to_owned(),
            buffer: "/tmp/other".to_owned(),
        });

        // Act
        let actions = app.on_message(Message::Key(key(KeyCode::Enter)));

        // Assert
        assert!(matches!(
            actions.as_slice(),
            [Action::StartWatch(path)] if path == Path::new("/tmp/other")
        ));
        assert!(app.prompt.is_none());
    }

    #[test]
    fn should_move_a_modified_file_to_the_top_of_watched() {
        // Arrange
        let mut app = app();
        app.watched = vec![PathBuf::from("/repo/a.txt"), PathBuf::from("/repo/b.txt")];

        // Act
        let event = WatchEvent::new(WatchEventKind::Modified, "/repo/b.txt");
        app.on_message(Message::Watch(event));

        // Assert
        assert_eq!(
            app.watched,
            [PathBuf::from("/repo/b.txt"), PathBuf::from("/repo/a.txt")]
        );
    }

    #[test]
    fn should_remove_a_deleted_file_from_watched() {
        // Arrange
        let mut app = app();
        app.watched = vec![PathBuf::from("/repo/a.txt"), PathBuf::from("/repo/b.txt")];

        // Act
        let event = WatchEvent::new(WatchEventKind::Removed, "/repo/a.txt");
        app.on_message(Message::Watch(event));

        // Assert
        assert_eq!(app.watched, [PathBuf::from("/repo/b.txt")]);
    }

    #[test]
    fn should_ignore_a_change_outside_the_watched_folder() {
        // Arrange
        let mut app = app();

        // Act
        let event = WatchEvent::new(WatchEventKind::Created, "/elsewhere/a.txt");
        app.on_message(Message::Watch(event));

        // Assert
        assert!(app.watched.is_empty());
    }

    #[test]
    fn should_paste_and_translate_when_the_clipboard_has_text() {
        // Arrange
        let mut app = app();
        app.clipboard = Box::new(FakeClipboard {
            content: Mutex::new("hello".to_owned()),
            written: Mutex::new(Vec::new()),
        });
        app.modal = Modal::Translator;

        // Act
        let actions = app.on_message(Message::Key(chord(KeyCode::Char('v'), KeyModifiers::ALT)));

        // Assert
        assert_eq!(app.translator.input, "hello");
        assert!(matches!(actions.as_slice(), [Action::Translate { .. }]));
        assert!(matches!(app.translator.output, Output::Working));
    }

    #[test]
    fn should_type_a_plain_v_on_an_empty_input() {
        // Arrange
        let mut app = app();
        app.clipboard = Box::new(FakeClipboard {
            content: Mutex::new("hello".to_owned()),
            written: Mutex::new(Vec::new()),
        });
        app.modal = Modal::Translator;

        // Act: `V` is text now; paste is `Alt+V` (D84, AC-9).
        let actions = app.on_message(Message::Key(key(KeyCode::Char('v'))));

        // Assert
        assert_eq!(app.translator.input, "v");
        assert!(actions.is_empty());
    }

    #[test]
    fn should_type_a_plain_t_on_an_empty_input() {
        // Arrange
        let mut app = app();
        app.modal = Modal::Translator;

        // Act: `T` is text now; the selector is `Alt+T` (D84, AC-23).
        app.on_message(Message::Key(key(KeyCode::Char('t'))));

        // Assert
        assert_eq!(app.translator.input, "t");
        assert!(app.translator.list.is_none());
    }

    #[test]
    fn should_type_a_plain_s_on_an_empty_input() {
        // Arrange
        let mut app = app();
        app.modal = Modal::Translator;

        // Act: a sentence can start with `S`; the selector is `Alt+S` (D84).
        app.on_message(Message::Key(key(KeyCode::Char('s'))));

        // Assert
        assert_eq!(app.translator.input, "s");
        assert!(app.translator.list.is_none());
    }

    #[test]
    fn should_not_open_the_source_list_when_ctrl_s_is_pressed() {
        // Arrange
        let mut app = app();
        app.modal = Modal::Translator;

        // Act: only the Alt chord is bound; Ctrl+S is terminal flow control.
        app.on_message(Message::Key(chord(
            KeyCode::Char('s'),
            KeyModifiers::CONTROL,
        )));

        // Assert
        assert!(app.translator.list.is_none());
        assert_eq!(app.translator.input, "");
    }

    #[test]
    fn should_append_a_plain_v_to_the_input() {
        // Arrange
        let mut app = app();
        app.modal = Modal::Translator;
        app.translator.input = "a".to_owned();

        // Act
        app.on_message(Message::Key(key(KeyCode::Char('v'))));

        // Assert
        assert_eq!(app.translator.input, "av");
    }

    #[test]
    fn should_copy_the_result_when_the_chord_is_pressed() {
        // Arrange
        let mut app = app();
        app.clipboard = Box::new(FakeClipboard {
            content: Mutex::new(String::new()),
            written: Mutex::new(Vec::new()),
        });
        app.translator.output = Output::Done("olá".to_owned());
        app.modal = Modal::Translator;

        // Act
        app.on_message(Message::Key(chord(KeyCode::Char('y'), KeyModifiers::ALT)));

        // Assert: the fake recorded the write.
        assert!(app.translator.message.is_some());
    }

    #[test]
    fn should_ignore_a_stale_translation_answer() {
        // Arrange
        let mut app = app();
        app.translator.generation = 2;
        app.translator.output = Output::Working;

        // Act
        app.on_message(Message::Translated {
            generation: 1,
            result: Ok(Translation::new("stale")),
        });

        // Assert
        assert!(matches!(app.translator.output, Output::Working));
    }

    #[test]
    fn should_accept_the_current_translation_answer() {
        // Arrange
        let mut app = app();
        app.translator.generation = 2;
        app.translator.output = Output::Working;

        // Act
        app.on_message(Message::Translated {
            generation: 2,
            result: Ok(Translation::new("olá")),
        });

        // Assert
        assert!(matches!(&app.translator.output, Output::Done(text) if text == "olá"));
    }

    #[test]
    fn should_open_the_source_list_and_accept_a_language() {
        // Arrange
        let mut app = app();
        app.modal = Modal::Translator;

        // Act
        app.on_message(Message::Key(chord(KeyCode::Char('s'), KeyModifiers::ALT)));
        for character in "braz".chars() {
            app.on_message(Message::Key(key(KeyCode::Char(character))));
        }
        app.on_message(Message::Key(key(KeyCode::Enter)));

        // Assert
        assert_eq!(app.source.as_str(), "pt-BR");
        assert!(app.translator.list.is_none());
    }

    #[test]
    fn should_move_the_language_selection_with_ctrl_n_and_ctrl_p() {
        // Arrange: Ctrl+N moves down from the current target.
        let mut next = app();
        next.modal = Modal::Translator;
        next.on_message(Message::Key(chord(KeyCode::Char('t'), KeyModifiers::ALT)));

        // Act
        next.on_message(Message::Key(chord(
            KeyCode::Char('n'),
            KeyModifiers::CONTROL,
        )));
        next.on_message(Message::Key(key(KeyCode::Enter)));

        // Assert
        assert_ne!(next.target.as_str(), "pt-BR");

        // Arrange: Ctrl+P moves up from the current target.
        let mut previous = app();
        previous.modal = Modal::Translator;
        previous.on_message(Message::Key(chord(KeyCode::Char('t'), KeyModifiers::ALT)));

        // Act
        previous.on_message(Message::Key(chord(
            KeyCode::Char('p'),
            KeyModifiers::CONTROL,
        )));
        previous.on_message(Message::Key(key(KeyCode::Enter)));

        // Assert
        assert_ne!(previous.target.as_str(), "pt-BR");
    }

    #[test]
    fn should_keep_the_previous_language_when_the_list_is_closed_with_escape() {
        // Arrange
        let mut app = app();
        app.modal = Modal::Translator;

        // Act
        app.on_message(Message::Key(chord(KeyCode::Char('t'), KeyModifiers::ALT)));
        app.on_message(Message::Key(key(KeyCode::End)));
        app.on_message(Message::Key(key(KeyCode::Esc)));

        // Assert
        assert_eq!(app.target.as_str(), "pt-BR");
        assert!(app.translator.list.is_none());
    }

    #[test]
    fn should_show_the_not_text_state_when_a_binary_file_is_opened() {
        // Arrange
        let mut app = app();
        app.files = Box::new(FakeFiles::binary());

        // Act
        app.open_diff(PathBuf::from("/repo/image.png"));

        // Assert
        assert!(matches!(app.diff, Some(DiffState::NotText { .. })));
        assert_eq!(app.modal(), Modal::Diff);
    }

    #[test]
    fn should_request_a_diff_when_a_text_file_is_opened() {
        // Arrange
        let mut app = app();

        // Act
        let actions = app.open_diff(PathBuf::from("/repo/notes.txt"));

        // Assert
        assert!(
            matches!(actions.as_slice(), [Action::LoadDiff(path)] if path == Path::new("/repo/notes.txt"))
        );
        assert!(matches!(app.diff, Some(DiffState::Loading { .. })));
    }

    #[test]
    fn should_refresh_git_after_a_watch_event_once_the_interval_passes() {
        // Arrange
        let mut app = app();
        let start = Instant::now();
        app.on_message(Message::Tick(start));
        app.on_watch(WatchEvent::new(WatchEventKind::Modified, "/repo/a.txt"));

        // Act
        let actions = app.on_message(Message::Tick(start + Duration::from_secs(2)));

        // Assert
        assert!(
            actions
                .iter()
                .any(|action| matches!(action, Action::RefreshGit))
        );
    }

    #[test]
    fn should_store_the_selected_language_slot() {
        // Act
        let list = LanguageListState::new(
            LanguageSlot::Source,
            robin_core::language::find("en").expect("en exists").code(),
        );

        // Assert
        assert_eq!(list.slot(), LanguageSlot::Source);
    }

    #[test]
    fn should_refresh_git_when_the_poll_interval_passes_without_an_event() {
        // Arrange
        let mut app = app();
        let start = Instant::now();

        // Act
        let actions = app.on_message(Message::Tick(start + Duration::from_secs(2)));

        // Assert
        assert!(
            actions
                .iter()
                .any(|action| matches!(action, Action::RefreshGit))
        );
    }

    #[test]
    fn should_refresh_the_tree_when_the_poll_interval_passes() {
        // Arrange
        let mut app = app();
        let start = Instant::now();

        // Act
        let actions = app.on_message(Message::Tick(start + Duration::from_secs(5)));

        // Assert
        assert!(
            actions
                .iter()
                .any(|action| matches!(action, Action::LoadTree))
        );
    }

    #[test]
    fn should_not_start_a_second_tree_walk_while_one_is_running() {
        // Arrange
        let mut app = app();
        let start = Instant::now();
        let first = app.on_message(Message::Tick(start + Duration::from_secs(5)));

        // Act
        let second = app.on_message(Message::Tick(start + Duration::from_secs(10)));

        // Assert
        assert!(
            first
                .iter()
                .any(|action| matches!(action, Action::LoadTree))
        );
        assert!(
            !second
                .iter()
                .any(|action| matches!(action, Action::LoadTree))
        );
    }

    #[test]
    fn should_keep_the_rows_when_a_tree_refresh_fails() {
        // Arrange
        let mut app = app();
        app.on_message(Message::Tree(Ok(vec![PathBuf::from("/repo/a.txt")])));
        assert_eq!(app.tree.ready().map(|tree| tree.rows().len()), Some(1));

        // Act
        app.on_message(Message::Tree(Err(CatalogError::NotFound)));

        // Assert
        assert_eq!(app.tree.ready().map(|tree| tree.rows().len()), Some(1));
        assert!(app.status.is_some());
    }

    #[test]
    fn should_report_a_tree_failure_when_nothing_was_loaded_yet() {
        // Arrange
        let mut app = app();

        // Act
        app.on_message(Message::Tree(Err(CatalogError::NotFound)));

        // Assert
        assert!(matches!(app.tree, LoadState::Failed(_)));
    }

    #[test]
    fn should_mark_a_created_file_when_the_watcher_reports_a_creation() {
        // Arrange
        let mut app = app();
        app.watched_state = LoadState::Ready(());

        // Act
        app.on_message(Message::Watch(WatchEvent::new(
            WatchEventKind::Created,
            "/repo/new.txt",
        )));

        // Assert
        assert_eq!(
            app.watched_changes.get(Path::new("/repo/new.txt")),
            Some(&ChangeMark::Created)
        );
    }

    #[test]
    fn should_mark_a_modified_file_when_the_watcher_reports_a_modification() {
        // Arrange
        let mut app = app();
        app.watched_state = LoadState::Ready(());

        // Act
        app.on_message(Message::Watch(WatchEvent::new(
            WatchEventKind::Modified,
            "/repo/a.txt",
        )));

        // Assert
        assert_eq!(
            app.watched_changes.get(Path::new("/repo/a.txt")),
            Some(&ChangeMark::Modified)
        );
    }

    #[test]
    fn should_keep_the_created_marker_when_the_file_is_modified_again() {
        // Arrange
        let mut app = app();
        app.watched_state = LoadState::Ready(());
        app.on_message(Message::Watch(WatchEvent::new(
            WatchEventKind::Created,
            "/repo/new.txt",
        )));

        // Act
        app.on_message(Message::Watch(WatchEvent::new(
            WatchEventKind::Modified,
            "/repo/new.txt",
        )));

        // Assert
        assert_eq!(
            app.watched_changes.get(Path::new("/repo/new.txt")),
            Some(&ChangeMark::Created)
        );
    }

    #[test]
    fn should_clear_the_marker_when_the_row_is_selected() {
        // Arrange
        let mut app = app();
        app.focus = Pane::Watched;
        app.watched = vec![PathBuf::from("/repo/a.txt"), PathBuf::from("/repo/b.txt")];
        app.watched_state = LoadState::Ready(());
        app.watched_changes
            .insert(PathBuf::from("/repo/b.txt"), ChangeMark::Modified);

        // Act
        app.on_message(Message::Key(key(KeyCode::Char('j'))));

        // Assert
        assert!(!app.watched_changes.contains_key(Path::new("/repo/b.txt")));
    }

    #[test]
    fn should_clear_the_marker_when_the_file_is_opened() {
        // Arrange
        let mut app = app();
        app.focus = Pane::Watched;
        app.watched = vec![PathBuf::from("/repo/a.txt")];
        app.watched_state = LoadState::Ready(());
        app.watched_changes
            .insert(PathBuf::from("/repo/a.txt"), ChangeMark::Created);

        // Act
        app.on_message(Message::Key(key(KeyCode::Enter)));

        // Assert
        assert!(app.watched_changes.is_empty());
    }

    #[test]
    fn should_type_a_plain_y_on_an_empty_input() {
        // Arrange
        let mut app = app();
        app.modal = Modal::Translator;
        app.translator.output = Output::Done("olá".to_owned());

        // Act: `Y` is text now; copy is `Alt+Y` or `Ctrl+Y` (D84).
        app.on_message(Message::Key(key(KeyCode::Char('y'))));

        // Assert
        assert_eq!(app.translator.input, "y");
        assert!(app.translator.message.is_none());
    }

    #[test]
    fn should_copy_when_ctrl_y_is_pressed_at_any_time() {
        // Arrange
        let mut app = app();
        app.modal = Modal::Translator;
        app.translator.input = "texto".to_owned();
        app.translator.output = Output::Done("olá".to_owned());

        // Act
        app.on_message(Message::Key(chord(
            KeyCode::Char('y'),
            KeyModifiers::CONTROL,
        )));

        // Assert
        assert!(app.translator.message.is_some());
        assert_eq!(app.translator.input, "texto");
    }

    #[test]
    fn should_append_a_plain_y_to_the_input() {
        // Arrange
        let mut app = app();
        app.modal = Modal::Translator;
        app.translator.input = "a".to_owned();

        // Act
        app.on_message(Message::Key(key(KeyCode::Char('y'))));

        // Assert
        assert_eq!(app.translator.input, "ay");
    }

    #[test]
    fn should_not_copy_when_alt_c_is_pressed() {
        // Arrange
        let mut app = app();
        app.modal = Modal::Translator;
        app.translator.output = Output::Done("olá".to_owned());

        // Act
        app.on_message(Message::Key(chord(KeyCode::Char('c'), KeyModifiers::ALT)));

        // Assert
        assert!(app.translator.message.is_none());
    }

    #[test]
    fn should_toggle_the_cursor_when_half_a_second_passes() {
        // Arrange
        let mut app = app();
        let start = Instant::now();
        let before = app.translator.cursor_on;

        // Act
        app.on_message(Message::Tick(start));
        let after_a_tick = app.translator.cursor_on;
        app.on_message(Message::Tick(start + Duration::from_millis(500)));
        let after_half_a_second = app.translator.cursor_on;

        // Assert
        assert_ne!(before, after_a_tick);
        assert_eq!(before, after_half_a_second);
    }

    #[test]
    fn should_resolve_a_relative_watch_path_against_the_repository_root() {
        // Arrange
        let mut app = app();
        app.focus = Pane::Watched;
        app.on_message(Message::Key(key(KeyCode::Char('a'))));
        for character in "subdir".chars() {
            app.on_message(Message::Key(key(KeyCode::Char(character))));
        }

        // Act
        let actions = app.on_message(Message::Key(key(KeyCode::Enter)));

        // Assert
        assert!(
            matches!(actions.as_slice(), [Action::StartWatch(path)] if path == Path::new("/repo/subdir"))
        );
    }

    #[test]
    fn should_keep_the_last_git_status_when_a_refresh_fails() {
        // Arrange
        let mut app = app();
        let status = GitStatus::new(Some("main".to_owned()), vec![" M a.txt".to_owned()]);
        app.on_message(Message::GitStatus(Ok(status.clone())));

        // Act
        app.on_message(Message::GitStatus(Err(GitError::Timeout)));

        // Assert
        assert_eq!(app.git_status.ready(), Some(&status));
        assert!(app.status.is_some());
    }

    #[test]
    fn should_keep_the_last_git_log_when_a_refresh_fails() {
        // Arrange
        let mut app = app();
        let log = GitLog::new(vec!["abc123 first".to_owned()]);
        app.on_message(Message::GitLog(Ok(log.clone())));

        // Act
        app.on_message(Message::GitLog(Err(GitError::Unavailable {
            message: "git is missing".to_owned(),
        })));

        // Assert
        assert_eq!(app.git_log.ready(), Some(&log));
        assert!(app.status.is_some());
    }

    #[test]
    fn should_report_a_git_failure_when_the_pane_never_loaded() {
        // Arrange
        let mut app = app();

        // Act
        app.on_message(Message::GitLog(Err(GitError::NotARepository)));

        // Assert
        assert!(matches!(app.git_log, LoadState::Failed(_)));
    }

    #[test]
    fn should_mark_the_startup_refreshes_as_in_flight() {
        // Arrange
        let mut app = app();
        let start = Instant::now();

        // Act
        app.mark_initial_refreshes();
        let actions = app.on_message(Message::Tick(start + Duration::from_secs(5)));

        // Assert
        assert!(
            !actions
                .iter()
                .any(|action| matches!(action, Action::LoadTree))
        );
        assert!(app.git_refreshing);
        assert!(app.tree_refreshing);
    }

    #[test]
    fn should_open_the_diff_from_the_watched_pane_when_d_is_pressed() {
        // Arrange
        let mut app = app();
        app.focus = Pane::Watched;
        app.watched = vec![PathBuf::from("/repo/a.txt")];
        app.watched_state = LoadState::Ready(());

        // Act
        let actions = app.on_message(Message::Key(key(KeyCode::Char('d'))));

        // Assert
        assert_eq!(app.modal, Modal::Diff);
        assert!(
            matches!(actions.as_slice(), [Action::LoadDiff(path)] if path == Path::new("/repo/a.txt"))
        );
    }

    #[test]
    fn should_scroll_the_git_log_when_j_is_pressed() {
        // Arrange
        let mut app = app();
        app.focus = Pane::GitLog;
        app.git_log = LoadState::Ready(GitLog::new(vec![
            "a".to_owned(),
            "b".to_owned(),
            "c".to_owned(),
        ]));

        // Act
        app.on_message(Message::Key(key(KeyCode::Char('j'))));

        // Assert
        assert_eq!(app.log_offset, 1);
    }

    #[test]
    fn should_close_the_diff_when_q_is_pressed() {
        // Arrange
        let mut app = app();
        app.modal = Modal::Diff;
        app.diff = Some(DiffState::Empty {
            path: PathBuf::from("/repo/a.txt"),
        });

        // Act
        app.on_message(Message::Key(key(KeyCode::Char('q'))));

        // Assert
        assert_eq!(app.modal, Modal::Home);
        assert!(app.diff.is_none());
    }

    #[test]
    fn should_scroll_the_diff_when_j_and_k_are_pressed() {
        // Arrange
        let mut app = app();
        app.modal = Modal::Diff;
        app.diff = Some(DiffState::Empty {
            path: PathBuf::from("/repo/a.txt"),
        });

        // Act
        app.on_message(Message::Key(key(KeyCode::Char('j'))));
        app.on_message(Message::Key(key(KeyCode::Char('j'))));
        app.on_message(Message::Key(key(KeyCode::Char('k'))));

        // Assert
        assert_eq!(app.diff_offset, 1);
    }

    #[test]
    fn should_request_a_tree_walk_after_a_repository_event() {
        // Arrange
        let mut app = app();
        let start = Instant::now();

        // Act
        app.on_message(Message::RepoWatch(WatchEvent::new(
            WatchEventKind::Modified,
            "/repo/src/main.rs",
        )));
        let actions = app.on_message(Message::Tick(start + Duration::from_millis(300)));

        // Assert
        assert!(
            actions
                .iter()
                .any(|action| matches!(action, Action::LoadTree))
        );
    }
}
