//! Rendering: the home screen, the diff overlay, and the translator modal.
//!
//! Every layout is a pure function of the terminal or modal size, so the
//! geometry rules from SPEC §7 (D68) can be asserted without a terminal. Text
//! that came from outside the process has already passed through
//! [`robin_core::sanitize::external_text`] in the domain layer, but the diff
//! body is sanitised again here because `git diff` is decoded as raw bytes.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear, Paragraph, Wrap};
use robin_core::catalog::label;
use robin_core::config::LanguageSlot;
use robin_core::diff::{Diff, DiffLineKind};
use robin_core::language::{self, LanguageCode};
use robin_core::monitor::Gpu;
use robin_core::sanitize::{external_text, single_line};

use crate::app::{App, DiffState, LoadState, Modal, Output, Pane, Prompt};
use crate::language_list::LanguageListState;
use crate::tree::Row;

/// Background for a line the change adds (AC-5). Faint green.
const ADDED_BG: Color = Color::Rgb(20, 48, 20);

/// Background for a line the change removes (AC-5). Faint red.
const REMOVED_BG: Color = Color::Rgb(48, 20, 20);

/// The six home panes, with the gaps between them already applied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HomeLayout {
    /// `[1]` repository tree.
    pub tree: Rect,
    /// `[2]` watched files.
    pub watched: Rect,
    /// `[3]` tools.
    pub tools: Rect,
    /// The unkeyed system monitor.
    pub monitor: Rect,
    /// `[4]` git status.
    pub git_status: Rect,
    /// `[5]` git log.
    pub git_log: Rect,
}

/// Lays the home screen out inside `area`.
///
/// The proportions follow the Figma home frame (SPEC D70): a narrow left
/// column, a wide middle column, a medium right column, and a short bottom row
/// for tools and the system monitor.
pub fn home(area: Rect) -> HomeLayout {
    let inner = inset(area, 1);
    let columns = Layout::horizontal([
        Constraint::Percentage(25),
        Constraint::Percentage(42),
        Constraint::Percentage(33),
    ])
    .split(inner);

    let left = Layout::vertical([Constraint::Percentage(74), Constraint::Percentage(26)])
        .split(columns[0]);
    let middle = Layout::vertical([Constraint::Percentage(74), Constraint::Percentage(26)])
        .split(columns[1]);
    let right = Layout::vertical([Constraint::Percentage(41), Constraint::Percentage(59)])
        .split(columns[2]);

    HomeLayout {
        tree: left[0],
        tools: left[1],
        watched: middle[0],
        monitor: middle[1],
        git_status: right[0],
        git_log: right[1],
    }
}

/// Returns the translator modal's rectangle.
///
/// At most the screen minus two cells, at most 100 columns wide, and at most
/// 80% of the height (SPEC §7, D68). Centred on the screen.
pub fn modal_area(area: Rect) -> Rect {
    let width = area.width.saturating_sub(2).min(100);
    let cap = (u32::from(area.height) * 80 / 100) as u16;
    let height = area.height.saturating_sub(2).min(cap);

    Rect::new(
        area.x + area.width.saturating_sub(width) / 2,
        area.y + area.height.saturating_sub(height) / 2,
        width,
        height,
    )
}

/// Splits the modal's interior into the source and result panels.
pub fn translator_panels(modal: Rect) -> (Rect, Rect) {
    let columns = Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)])
        .spacing(1)
        .split(inset(modal, 1));

    (columns[0], columns[1])
}

/// Returns the body of a panel, below its border and its two header rows.
pub fn panel_body(panel: Rect) -> Rect {
    Rect::new(
        panel.x.saturating_add(1),
        panel.y.saturating_add(3),
        panel.width.saturating_sub(2),
        panel.height.saturating_sub(4),
    )
}

/// Returns the language overlay's rectangle, anchored below the source panel's
/// header rows.
///
/// The height is the smaller of the space the anchor leaves and
/// `modal_height − 4`, floored at five rows but never larger than the panel
/// body. When the modal is shorter than nine rows the overlay fills the body,
/// which still scrolls (SPEC §7, D68, AC-29).
pub fn language_overlay(modal: Rect, panel: Rect) -> Rect {
    let body = panel_body(panel);

    if modal.height < 9 {
        return body;
    }

    let cap = modal.height.saturating_sub(4);
    let height = body.height.min(cap).max(5).min(body.height);

    Rect::new(body.x, body.y, body.width, height)
}

/// Draws one frame.
pub fn draw(frame: &mut Frame, app: &mut App) {
    let area = frame.area();
    if area.width == 0 || area.height == 0 {
        return;
    }

    match app.modal {
        Modal::Home => draw_home(frame, area, app),
        Modal::Translator => {
            draw_home(frame, area, app);
            draw_translator(frame, area, app);
        }
        Modal::Diff => draw_diff(frame, area, app),
    }
}

fn draw_home(frame: &mut Frame, area: Rect, app: &mut App) {
    let layout = home(area);

    draw_tree(frame, layout.tree, app);
    draw_watched(frame, layout.watched, app);
    draw_tools(frame, layout.tools, app);
    draw_monitor(frame, layout.monitor, app);
    draw_git_status(frame, layout.git_status, app);
    draw_git_log(frame, layout.git_log, app);

    if let Some(status) = &app.status {
        draw_status(frame, area, status);
    }
    if let Some(prompt) = &app.prompt {
        draw_prompt(frame, area, prompt);
    }
}

fn draw_tree(frame: &mut Frame, area: Rect, app: &mut App) {
    let focused = app.focus == Pane::Tree;
    let block = panel_block(
        pane_title(focused, &numbered(Pane::Tree, "File tree")),
        focused,
    );
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let height = usize::from(inner.height);
    let lines = match &mut app.tree {
        LoadState::Ready(tree) => {
            tree.ensure_visible(height);
            let offset = tree.offset();
            let selected = tree.selected();

            tree.rows()
                .iter()
                .enumerate()
                .skip(offset)
                .take(height)
                .map(|(index, row)| {
                    tree_line(row, tree.is_path_collapsed(&row.path), index == selected)
                })
                .collect()
        }
        LoadState::Loading => message_lines("loading the repository tree…"),
        LoadState::Failed(message) => message_lines(message),
    };

    frame.render_widget(Paragraph::new(lines), inner);
}

fn draw_watched(frame: &mut Frame, area: Rect, app: &mut App) {
    let focused = app.focus == Pane::Watched;
    let block = panel_block(
        pane_title(focused, &numbered(Pane::Watched, "Watched files")),
        focused,
    );
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.height == 0 {
        return;
    }

    let hint = Rect::new(inner.x, inner.y, inner.width, 1);
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            "[A] Change watched folder",
            dim_style(),
        ))),
        hint,
    );

    let list = Rect::new(inner.x, inner.y + 1, inner.width, inner.height - 1);
    let height = usize::from(list.height);

    let lines = match &app.watched_state {
        LoadState::Loading => message_lines("waiting for the watcher…"),
        LoadState::Failed(message) => message_lines(message),
        LoadState::Ready(()) if app.watched.is_empty() => {
            message_lines("this folder is empty; choose another folder")
        }
        LoadState::Ready(()) => {
            let offset = visible_offset(
                app.watched_selected,
                app.watched_offset,
                app.watched.len(),
                height,
            );
            app.watched_offset = offset;

            app.watched
                .iter()
                .enumerate()
                .skip(offset)
                .take(height)
                .map(|(index, path)| path_line(path, index == app.watched_selected))
                .collect()
        }
    };

    frame.render_widget(Paragraph::new(lines), list);
}

fn draw_tools(frame: &mut Frame, area: Rect, app: &mut App) {
    let focused = app.focus == Pane::Tools;
    let block = panel_block(
        pane_title(focused, &numbered(Pane::Tools, "Tools")),
        focused,
    );
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let mut lines = vec![
        Line::from("[A] Translator"),
        Line::from(Span::styled("[B] Future option", dim_style())),
        Line::from(Span::styled("[C] Future option", dim_style())),
        Line::from(Span::styled("[D] Future option", dim_style())),
        Line::from(Span::styled("[E] Future option", dim_style())),
    ];

    if !app.warnings.is_empty() {
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled("config warnings:", dim_style())));
        for warning in &app.warnings {
            lines.push(Line::from(Span::styled(
                external_text(warning),
                Style::new().fg(Color::Yellow),
            )));
        }
    }

    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), inner);
}

fn draw_monitor(frame: &mut Frame, area: Rect, app: &mut App) {
    let block = panel_block(pane_title(false, "System monitor"), false);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let mut lines = Vec::new();
    if let Some(error) = &app.metrics_error {
        lines.extend(message_lines(error));
    } else if let Some(metrics) = &app.metrics {
        lines.push(Line::from(format!("CPU  {:>5.1}%", metrics.cpu_percent)));
        lines.push(Line::from(format!(
            "RAM  {} / {}",
            mebibytes(metrics.memory_used),
            mebibytes(metrics.memory_total)
        )));
        lines.push(Line::from(match metrics.gpu {
            Gpu::Percent(usage) => format!("GPU  {usage:.1}%"),
            Gpu::Unavailable => "GPU  n/a".to_owned(),
        }));
    } else {
        lines.push(Line::from(Span::styled("sampling…", dim_style())));
    }

    frame.render_widget(Paragraph::new(lines), inner);
}

fn draw_git_status(frame: &mut Frame, area: Rect, app: &mut App) {
    let focused = app.focus == Pane::GitStatus;
    let block = panel_block(
        pane_title(focused, &numbered(Pane::GitStatus, "Git status")),
        focused,
    );
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let mut lines = if !app.in_repo {
        message_lines("not a git repository; open Robin inside a repository to see status")
    } else {
        match &app.git_status {
            LoadState::Loading => message_lines("reading git status…"),
            LoadState::Failed(message) => message_lines(message),
            LoadState::Ready(status) => {
                let mut lines = Vec::new();
                match status.branch() {
                    Some(branch) => lines.push(Line::from(Span::styled(
                        format!("*Branch: {branch}"),
                        Style::new().add_modifier(Modifier::BOLD),
                    ))),
                    None => {
                        lines.push(Line::from(Span::styled("*Branch: (detached)", dim_style())))
                    }
                }
                if status.entries().is_empty() {
                    lines.push(Line::from(Span::styled("working tree clean", dim_style())));
                } else {
                    for entry in status.entries() {
                        lines.push(Line::from(entry.clone()));
                    }
                }
                lines
            }
        }
    };

    let height = usize::from(inner.height);
    let max = lines.len().saturating_sub(height);
    app.status_offset = app.status_offset.min(max);
    let offset = app.status_offset;
    lines.drain(..offset.min(lines.len()));

    frame.render_widget(Paragraph::new(lines), inner);
}

fn draw_git_log(frame: &mut Frame, area: Rect, app: &mut App) {
    let focused = app.focus == Pane::GitLog;
    let block = panel_block(
        pane_title(focused, &numbered(Pane::GitLog, "Git log")),
        focused,
    );
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let mut lines = if !app.in_repo {
        message_lines("not a git repository; open Robin inside a repository to see the log")
    } else {
        match &app.git_log {
            LoadState::Loading => message_lines("reading git log…"),
            LoadState::Failed(message) => message_lines(message),
            LoadState::Ready(log) if log.is_empty() => message_lines("no commits yet"),
            LoadState::Ready(log) => log
                .entries()
                .iter()
                .map(|entry| Line::from(entry.clone()))
                .collect(),
        }
    };

    let height = usize::from(inner.height);
    let max = lines.len().saturating_sub(height);
    app.log_offset = app.log_offset.min(max);
    let offset = app.log_offset;
    lines.drain(..offset.min(lines.len()));

    frame.render_widget(Paragraph::new(lines), inner);
}

fn draw_translator(frame: &mut Frame, area: Rect, app: &mut App) {
    let modal = modal_area(area);
    if modal.width < 20 || modal.height < 6 {
        return;
    }

    frame.render_widget(Clear, modal);
    let outer = Block::bordered()
        .title_top(Line::from(" [ESC] - Close "))
        .title_bottom(Line::from(format!(" engine: {} ", app.engine)));
    frame.render_widget(outer, modal);

    let (left, right) = translator_panels(modal);

    draw_source_panel(frame, left, app);
    draw_result_panel(frame, right, app);

    if app.translator.list.is_some() {
        draw_language_overlay(frame, modal, left, app);
    }
}

fn draw_source_panel(frame: &mut Frame, panel: Rect, app: &App) {
    let block = Block::bordered();
    let inner = block.inner(panel);
    frame.render_widget(block, panel);

    if inner.height >= 1 {
        frame.render_widget(
            Paragraph::new(two_column("[1] - Original", "[V] Paste here", inner.width)),
            row(inner, 0),
        );
    }
    if inner.height >= 2 {
        frame.render_widget(
            Paragraph::new(Line::from(format!(
                "[S] Source: {}",
                language_header(&app.source)
            ))),
            row(inner, 1),
        );
    }

    let body = panel_body(panel);
    if body.height == 0 {
        return;
    }

    let lines = if app.translator.input.is_empty() {
        message_lines("Write or paste here")
    } else {
        app.translator
            .input
            .lines()
            .map(|line| Line::from(external_text(line)))
            .collect()
    };

    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), body);
}

fn draw_result_panel(frame: &mut Frame, panel: Rect, app: &App) {
    let block = Block::bordered();
    let inner = block.inner(panel);
    frame.render_widget(block, panel);

    if inner.height >= 1 {
        frame.render_widget(
            Paragraph::new(two_column("[2] - Result", "[C] Copy all", inner.width)),
            row(inner, 0),
        );
    }
    if inner.height >= 2 {
        frame.render_widget(
            Paragraph::new(Line::from(format!(
                "[T] Target: {}",
                language_header(&app.target)
            ))),
            row(inner, 1),
        );
    }

    let body = panel_body(panel);
    if body.height == 0 {
        return;
    }

    let mut lines = match &app.translator.output {
        Output::Idle => message_lines("The translation appears here."),
        Output::Working => message_lines("translating…"),
        Output::Done(text) => text
            .lines()
            .map(|line| Line::from(line.to_owned()))
            .collect(),
        Output::Failed(error) => vec![Line::from(Span::styled(
            error.to_string(),
            Style::new().fg(Color::Yellow),
        ))],
    };

    if let Some(message) = &app.translator.message {
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(
            external_text(message),
            dim_style(),
        )));
    }

    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), body);
}

fn draw_language_overlay(frame: &mut Frame, modal: Rect, panel: Rect, app: &mut App) {
    let overlay = language_overlay(modal, panel);
    if overlay.width < 8 || overlay.height < 4 {
        return;
    }

    let list_rows = usize::from(overlay.height.saturating_sub(3));
    app.set_list_viewport(list_rows);

    frame.render_widget(Clear, overlay);
    let title = match app.translator.list.as_ref().map(LanguageListState::slot) {
        Some(LanguageSlot::Source) => " Source language ",
        _ => " Target language ",
    };
    let block = Block::bordered().title_top(Line::from(title));
    let inner = block.inner(overlay);
    frame.render_widget(block, overlay);

    let Some(list) = app.translator.list.as_ref() else {
        return;
    };

    let filter = Rect::new(inner.x, inner.y, inner.width, 1);
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            format!("> {}", list.filter()),
            Style::new().add_modifier(Modifier::BOLD),
        ))),
        filter,
    );

    let scrollbar = list.scrollbar(list_rows);
    let list_width = if scrollbar.is_some() {
        inner.width.saturating_sub(1)
    } else {
        inner.width
    };
    let list_area = Rect::new(
        inner.x,
        inner.y + 1,
        list_width,
        inner.height.saturating_sub(1),
    );
    let height = usize::from(list_area.height);
    let offset = list.visible_offset(height);
    let selected = list.selected();

    let lines: Vec<Line<'static>> = list
        .entries()
        .iter()
        .enumerate()
        .skip(offset)
        .take(height)
        .map(|(index, language)| {
            let is_selected = index == selected;
            let cursor = if is_selected { "› " } else { "  " };
            let style = if is_selected {
                Style::new().add_modifier(Modifier::REVERSED)
            } else {
                Style::new()
            };
            Line::from(Span::styled(
                format!("{cursor}{}", language.display()),
                style,
            ))
        })
        .collect();

    frame.render_widget(Paragraph::new(lines), list_area);

    if let Some(bar) = scrollbar {
        let buffer = frame.buffer_mut();
        let x = list_area.right().saturating_sub(1);
        for row in 0..bar.track_len {
            let symbol = if row >= bar.thumb_start && row < bar.thumb_start + bar.thumb_len {
                "█"
            } else {
                "│"
            };
            buffer.set_stringn(x, list_area.y + row as u16, symbol, 1, Style::new());
        }
    }
}

fn draw_diff(frame: &mut Frame, area: Rect, app: &mut App) {
    if area.width < 4 || area.height < 3 {
        return;
    }

    let Some(state) = app.diff.as_ref() else {
        return;
    };

    let title = format!(" Diff — {} ", label(state.path()));
    let block = Block::bordered().title_top(Line::from(title));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let lines = match state {
        DiffState::Ready { diff, .. } => diff_lines(diff),
        DiffState::Loading { .. } => message_lines("reading the diff…"),
        DiffState::Empty { .. } => message_lines("no changes to show; this file matches HEAD"),
        DiffState::NotText { .. } => {
            message_lines("not text; the file is binary or cannot be decoded")
        }
        DiffState::TooLarge { .. } => {
            message_lines("too large; the file exceeds the 2 MiB diff limit")
        }
        DiffState::OutsideRepo { .. } => {
            message_lines("outside the repository; git has no diff for this file")
        }
        DiffState::Failed { message, .. } => message_lines(message),
    };

    let height = usize::from(inner.height);
    let max = lines.len().saturating_sub(height);
    app.diff_offset = app.diff_offset.min(max);
    let visible: Vec<Line<'static>> = lines
        .into_iter()
        .skip(app.diff_offset)
        .take(height)
        .collect();

    frame.render_widget(Paragraph::new(visible), inner);
}

fn draw_prompt(frame: &mut Frame, area: Rect, prompt: &Prompt) {
    let width = area.width.saturating_sub(4).min(64);
    let height = 3;
    if width < 8 || area.height < height {
        return;
    }

    let rect = Rect::new(
        area.x + area.width.saturating_sub(width) / 2,
        area.y + area.height.saturating_sub(height) / 2,
        width,
        height,
    );
    frame.render_widget(Clear, rect);

    let block = Block::bordered().title_top(Line::from(format!(" {} ", prompt.label)));
    let inner = block.inner(rect);
    frame.render_widget(block, rect);
    frame.render_widget(
        Paragraph::new(Line::from(format!("{}█", external_text(&prompt.buffer)))),
        inner,
    );
}

fn draw_status(frame: &mut Frame, area: Rect, status: &str) {
    if area.height == 0 {
        return;
    }

    let rect = Rect::new(area.x, area.bottom() - 1, area.width, 1);
    frame.render_widget(Clear, rect);
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            external_text(status),
            Style::new().add_modifier(Modifier::REVERSED),
        ))),
        rect,
    );
}

fn tree_line(row: &Row, collapsed: bool, selected: bool) -> Line<'static> {
    let name = row
        .path
        .file_name()
        .map(|name| single_line(&name.to_string_lossy()))
        .unwrap_or_else(|| label(&row.path));
    let marker = if row.is_dir {
        if collapsed { "▸" } else { "▾" }
    } else {
        "·"
    };
    let suffix = if row.is_dir { "/" } else { "" };
    let cursor = if selected { "› " } else { "  " };
    let indent = "  ".repeat(row.depth);
    let style = if selected {
        Style::new().add_modifier(Modifier::REVERSED)
    } else if row.is_dir {
        Style::new().add_modifier(Modifier::BOLD)
    } else {
        Style::new()
    };

    Line::from(Span::styled(
        format!("{cursor}{indent}{marker} {name}{suffix}"),
        style,
    ))
}

fn path_line(path: &std::path::Path, selected: bool) -> Line<'static> {
    let cursor = if selected { "› " } else { "  " };
    let style = if selected {
        Style::new().add_modifier(Modifier::REVERSED)
    } else {
        Style::new()
    };

    Line::from(Span::styled(format!("{cursor}{}", label(path)), style))
}

fn diff_lines(diff: &Diff) -> Vec<Line<'static>> {
    let mut lines = Vec::new();

    for hunk in &diff.hunks {
        lines.push(Line::from(Span::styled(
            external_text(&hunk.header),
            Style::new().fg(Color::Cyan).add_modifier(Modifier::BOLD),
        )));

        for line in &hunk.lines {
            let (marker, style) = match line.kind {
                DiffLineKind::Added => ('+', Style::new().bg(ADDED_BG)),
                DiffLineKind::Removed => ('-', Style::new().bg(REMOVED_BG)),
                DiffLineKind::Context => (' ', Style::new()),
                DiffLineKind::NoNewline => ('\\', dim_style()),
            };
            lines.push(Line::from(Span::styled(
                format!("{marker}{}", external_text(&line.text)),
                style,
            )));
        }
    }

    if lines.is_empty() {
        lines.push(Line::from("no changes to show"));
    }

    lines
}

fn message_lines(message: &str) -> Vec<Line<'static>> {
    let sanitized = external_text(message);
    let mut lines: Vec<Line<'static>> = sanitized
        .lines()
        .map(|line| Line::from(Span::styled(line.to_owned(), dim_style())))
        .collect();

    if lines.is_empty() {
        lines.push(Line::from(String::new()));
    }

    lines
}

fn panel_block(title: String, focused: bool) -> Block<'static> {
    let style = if focused {
        Style::new().fg(Color::Cyan).add_modifier(Modifier::BOLD)
    } else {
        Style::new()
    };

    Block::bordered()
        .title_top(Line::from(title))
        .border_style(style)
}

fn pane_title(focused: bool, text: &str) -> String {
    if focused {
        format!("› {text} ")
    } else {
        format!(" {text} ")
    }
}

fn numbered(pane: Pane, name: &str) -> String {
    format!("[{}] - {name}", pane.number())
}

fn two_column(left: &str, right: &str, width: u16) -> Line<'static> {
    let used = left.chars().count() + right.chars().count();
    let padding = usize::from(width).saturating_sub(used);

    Line::from(vec![
        Span::raw(left.to_owned()),
        Span::raw(" ".repeat(padding)),
        Span::raw(right.to_owned()),
    ])
}

fn language_header(code: &LanguageCode) -> String {
    language::find(code.as_str()).map_or_else(
        || code.as_str().to_owned(),
        |language| language.english_name().to_owned(),
    )
}

fn row(area: Rect, index: u16) -> Rect {
    Rect::new(area.x, area.y.saturating_add(index), area.width, 1)
}

fn inset(area: Rect, margin: u16) -> Rect {
    let doubled = margin.saturating_mul(2);
    Rect::new(
        area.x.saturating_add(margin),
        area.y.saturating_add(margin),
        area.width.saturating_sub(doubled),
        area.height.saturating_sub(doubled),
    )
}

fn visible_offset(selected: usize, current: usize, len: usize, height: usize) -> usize {
    if height == 0 || len == 0 {
        return 0;
    }

    let max = len.saturating_sub(height);
    let mut offset = current.min(max);

    if selected < offset {
        offset = selected;
    } else if selected >= offset + height {
        offset = selected + 1 - height;
    }

    offset.min(max)
}

/// Formats memory in whole mebibytes.
///
/// MiB, not GiB: AC-8 requires the RAM figure to change between two samples,
/// and a tenth of a gibibyte is too coarse to show normal activity.
fn mebibytes(bytes: u64) -> String {
    format!("{} MiB", bytes / (1024 * 1024))
}

fn dim_style() -> Style {
    Style::new().add_modifier(Modifier::DIM)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::Mutex;

    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use ratatui::buffer::Buffer;
    use ratatui::layout::Position;

    use robin_core::clipboard::{Clipboard, ClipboardError};
    use robin_core::config::Engine;
    use robin_core::files::{FileError, FileProbe, Files};
    use robin_core::monitor::{Metrics, Monitor, MonitorError};

    use crate::app::{Message, Session};

    struct TextFiles;

    impl Files for TextFiles {
        fn probe(&self, _path: &std::path::Path) -> Result<FileProbe, FileError> {
            Ok(FileProbe::Text)
        }
    }

    struct MemoryClipboard {
        content: Mutex<String>,
    }

    impl Clipboard for MemoryClipboard {
        fn read(&self) -> Result<String, ClipboardError> {
            Ok(self.content.lock().expect("the lock is usable").clone())
        }

        fn write(&self, text: &str) -> Result<(), ClipboardError> {
            *self.content.lock().expect("the lock is usable") = text.to_owned();
            Ok(())
        }
    }

    struct StaticMonitor;

    impl Monitor for StaticMonitor {
        fn sample(&self) -> Result<Metrics, MonitorError> {
            Ok(Metrics {
                cpu_percent: 12.0,
                memory_used: 1024,
                memory_total: 4096,
                gpu: Gpu::Unavailable,
            })
        }
    }

    fn app_at(root: &str) -> App {
        let source = language::find("en").expect("en exists").code().clone();
        let target = language::find("pt-BR")
            .expect("pt-BR exists")
            .code()
            .clone();
        let session = Session {
            repo_root: PathBuf::from(root),
            watch_root: PathBuf::from(root),
            in_repo: true,
            engine: Engine::default(),
            source,
            target,
            warnings: Vec::new(),
        };

        App::new(
            session,
            Box::new(TextFiles),
            Box::new(MemoryClipboard {
                content: Mutex::new(String::new()),
            }),
            Box::new(StaticMonitor),
        )
    }

    fn render(app: &mut App, width: u16, height: u16) -> Buffer {
        let backend = TestBackend::new(width, height);
        let mut terminal = Terminal::new(backend).expect("the test terminal is usable");
        terminal
            .draw(|frame| draw(frame, app))
            .expect("the frame renders");

        terminal.backend().buffer().clone()
    }

    fn buffer_text(buffer: &Buffer) -> String {
        let area = *buffer.area();
        let mut text = String::new();

        for y in area.y..area.bottom() {
            for x in area.x..area.right() {
                text.push_str(
                    buffer
                        .cell(Position::new(x, y))
                        .map_or(" ", |cell| cell.symbol()),
                );
            }
            text.push('\n');
        }

        text
    }

    fn has_cell(buffer: &Buffer, symbol: &str, background: Color) -> bool {
        let area = *buffer.area();
        (area.y..area.bottom()).any(|y| {
            (area.x..area.right()).any(|x| {
                buffer
                    .cell(Position::new(x, y))
                    .is_some_and(|cell| cell.symbol() == symbol && cell.bg == background)
            })
        })
    }

    fn overlaps(left: Rect, right: Rect) -> bool {
        left.x < right.right()
            && right.x < left.right()
            && left.y < right.bottom()
            && right.y < left.bottom()
    }

    #[test]
    fn should_render_the_six_home_panes_at_120_by_40() {
        // Arrange
        let mut app = app_at("/repo");
        app.on_message(Message::Tree(Ok(vec![
            PathBuf::from("/repo/README.md"),
            PathBuf::from("/repo/src/main.rs"),
        ])));
        app.watched = vec![PathBuf::from("/repo/src/main.rs")];
        app.watched_state = LoadState::Ready(());

        // Act
        let buffer = render(&mut app, 120, 40);
        let text = buffer_text(&buffer);

        // Assert
        for expected in [
            "[1] - File tree",
            "[2] - Watched files",
            "[3] - Tools",
            "[4] - Git status",
            "[5] - Git log",
            "System monitor",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in:\n{text}");
        }
    }

    #[test]
    fn should_keep_every_home_pane_apart_at_80_by_24() {
        // Arrange
        let area = Rect::new(0, 0, 80, 24);

        // Act
        let layout = home(area);
        let panes = [
            layout.tree,
            layout.watched,
            layout.tools,
            layout.monitor,
            layout.git_status,
            layout.git_log,
        ];

        // Assert
        for (index, pane) in panes.iter().enumerate() {
            assert!(pane.width > 0 && pane.height > 0);
            for other in &panes[index + 1..] {
                assert!(!overlaps(*pane, *other), "{pane:?} overlaps {other:?}");
            }
        }
    }

    #[test]
    fn should_render_the_home_screen_and_both_overlays_at_80_by_24() {
        // Arrange
        let mut app = app_at("/repo");
        app.on_message(Message::Tree(Ok(vec![PathBuf::from("/repo/a.txt")])));

        // Act: home, translator, and diff all render without a panic.
        let _ = render(&mut app, 80, 24);
        app.modal = Modal::Translator;
        let _ = render(&mut app, 80, 24);
        app.modal = Modal::Diff;
        app.diff = Some(DiffState::Empty {
            path: PathBuf::from("/repo/a.txt"),
        });
        let _ = render(&mut app, 80, 24);

        // Assert: the diff overlay is not empty.
        let buffer = render(&mut app, 80, 24);
        assert!(buffer_text(&buffer).contains("no changes to show"));
    }

    #[test]
    fn should_mark_added_and_removed_lines_with_glyph_and_background() {
        // Arrange
        let mut app = app_at("/repo");
        let diff = robin_core::diff::parse("@@ -1 +1 @@\n-old\n+new\n").expect("the diff parses");
        app.diff = Some(DiffState::Ready {
            path: PathBuf::from("/repo/a.txt"),
            diff,
        });
        app.modal = Modal::Diff;

        // Act
        let buffer = render(&mut app, 80, 24);

        // Assert
        assert!(has_cell(&buffer, "+", ADDED_BG), "no added line marker");
        assert!(has_cell(&buffer, "-", REMOVED_BG), "no removed line marker");
    }

    #[test]
    fn should_render_a_crafted_file_name_literally() {
        // Arrange
        let mut app = app_at("/repo");
        let evil = PathBuf::from("/repo/\u{1b}]0;x\u{7}.rs");
        app.on_message(Message::Tree(Ok(vec![evil.clone()])));
        app.watched = vec![evil];
        app.watched_state = LoadState::Ready(());

        // Act
        let buffer = render(&mut app, 120, 40);
        let text = buffer_text(&buffer);

        // Assert
        assert!(
            text.contains("]0;x.rs"),
            "the literal name is missing:\n{text}"
        );
        assert!(!text.contains('\u{1b}'), "an escape reached the buffer");
        assert!(!text.contains('\u{7}'), "a bell reached the buffer");
    }

    #[test]
    fn should_show_the_configured_engine_in_the_translator_modal() {
        // Arrange
        let mut app = app_at("/repo");
        app.engine = Engine::parse("bing").expect("bing is a valid engine");
        app.modal = Modal::Translator;

        // Act
        let buffer = render(&mut app, 120, 40);
        let text = buffer_text(&buffer);

        // Assert
        assert!(
            text.contains("engine: bing"),
            "the engine is missing:\n{text}"
        );
    }

    #[test]
    fn should_size_the_language_overlay_from_the_modal() {
        // Arrange: 120×40 puts the overlay at 26 rows, the anchor's limit.
        let large = Rect::new(0, 0, 120, 40);
        let large_modal = modal_area(large);
        let (large_left, _) = translator_panels(large_modal);

        // Arrange: 80×24 has 13 rows below the header and a 15-row cap.
        let small = Rect::new(0, 0, 80, 24);
        let small_modal = modal_area(small);
        let (small_left, _) = translator_panels(small_modal);

        // Act
        let large_overlay = language_overlay(large_modal, large_left);
        let small_overlay = language_overlay(small_modal, small_left);

        // Assert
        assert_eq!(large_modal.height, 32);
        assert_eq!(large_overlay.height, 26);
        assert_eq!(small_modal.height, 19);
        assert!(small_overlay.height >= 5);
        assert!(small_overlay.height <= small_modal.height - 4);
        assert!(small_overlay.bottom() <= small_modal.bottom());
        assert!(small_overlay.right() <= small_modal.right());
    }

    #[test]
    fn should_keep_the_result_labels_visible_while_the_list_is_open() {
        // Arrange
        let mut app = app_at("/repo");
        app.modal = Modal::Translator;
        let target = app.target.clone();
        app.translator.list = Some(LanguageListState::new(LanguageSlot::Target, &target));

        // Act
        let buffer = render(&mut app, 80, 24);
        let text = buffer_text(&buffer);

        // Assert
        assert!(
            text.contains("[2] - Result"),
            "the result title is hidden:\n{text}"
        );
        assert!(
            text.contains("[T] Target:"),
            "the target label is hidden:\n{text}"
        );
        assert!(
            text.contains("Target language"),
            "the overlay header is missing"
        );
    }

    #[test]
    fn should_draw_a_scrollbar_thumb_that_reaches_the_bottom_on_end() {
        // Arrange
        let mut app = app_at("/repo");
        app.modal = Modal::Translator;
        let target = app.target.clone();
        app.translator.list = Some(LanguageListState::new(LanguageSlot::Target, &target));

        let area = Rect::new(0, 0, 80, 24);
        let modal = modal_area(area);
        let (left, _) = translator_panels(modal);
        let overlay = language_overlay(modal, left);
        let inner = Rect::new(
            overlay.x + 1,
            overlay.y + 1,
            overlay.width - 2,
            overlay.height - 2,
        );
        let list_area = Rect::new(inner.x, inner.y + 1, inner.width - 1, inner.height - 1);

        // Act: initial frame has a thumb at the top.
        let buffer = render(&mut app, 80, 24);
        let column: Vec<_> = (list_area.y..list_area.bottom())
            .map(|y| {
                buffer
                    .cell(Position::new(list_area.right() - 1, y))
                    .map_or(" ", |cell| cell.symbol())
                    .to_owned()
            })
            .collect();
        assert!(column.iter().any(|symbol| symbol == "█"));
        assert_eq!(column.first().map(String::as_str), Some("│"));

        // Act: End scrolls to Zulu.
        if let Some(list) = app.translator.list.as_mut() {
            list.to_end();
        }
        let buffer = render(&mut app, 80, 24);

        // Assert: the thumb reaches the bottom of the track.
        assert_eq!(
            buffer
                .cell(Position::new(list_area.right() - 1, list_area.bottom() - 1))
                .map(|cell| cell.symbol()),
            Some("█")
        );
    }

    #[test]
    fn should_hide_the_scrollbar_when_the_filter_matches_three_entries() {
        // Arrange
        let mut app = app_at("/repo");
        app.modal = Modal::Translator;
        let target = app.target.clone();
        let mut list = LanguageListState::new(LanguageSlot::Target, &target);
        for character in "chinese".chars() {
            list.push_filter(character);
        }
        assert_eq!(list.entries().len(), 3);
        app.translator.list = Some(list);

        // Act
        let buffer = render(&mut app, 80, 24);

        // Assert
        let area = *buffer.area();
        let thumbs = (area.y..area.bottom())
            .flat_map(|y| (area.x..area.right()).map(move |x| (x, y)))
            .filter(|(x, y)| {
                buffer
                    .cell(Position::new(*x, *y))
                    .is_some_and(|cell| cell.symbol() == "█")
            })
            .count();
        assert_eq!(thumbs, 0, "the scrollbar should be hidden");
    }
}
