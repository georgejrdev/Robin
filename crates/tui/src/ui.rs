//! Rendering: the home screen, the diff overlay, and the translator modal.
//!
//! Every layout is a pure function of the terminal or modal size, so the
//! geometry rules from SPEC §7 (D68) can be asserted without a terminal. Text
//! that came from outside the process has already passed through
//! [`robin_core::sanitize::external_text`] in the domain layer, but the diff
//! body is sanitised again here because `git diff` is decoded as raw bytes.

use std::path::Path;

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

use crate::app::{App, ChangeMark, DiffState, LoadState, Modal, Output, Pane, Prompt};
use crate::language_list::LanguageListState;
use crate::shortcuts::{Shortcut, Surface};
use crate::tree::Row;

/// Background for a line the change adds (AC-5). Faint green.
const ADDED_BG: Color = Color::Rgb(30, 58, 38);

/// Background for a line the change removes (AC-5). Faint red.
const REMOVED_BG: Color = Color::Rgb(66, 34, 40);

/// The opaque surface every overlapping view shares (D75, AC-35).
const SURFACE_BG: Color = Color::Rgb(35, 43, 54);

/// The foreground the surface uses (D75, AC-35).
const SURFACE_FG: Color = Color::Rgb(220, 227, 236);

/// The border the surface uses (D75, AC-35).
const SURFACE_BORDER: Color = Color::Rgb(76, 90, 110);

/// The six home panes plus the shortcut guide, with the gaps between them
/// already applied.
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
    /// The contextual shortcut guide (R37).
    pub shortcuts: Rect,
}

/// Lays the home screen out inside `area`.
///
/// The proportions follow the Figma home frame (SPEC D70): a narrow left
/// column, a wide middle column, a medium right column, and a short bottom row
/// for tools and the system monitor. The shortcut guide takes the Tools
/// height at the bottom of the right column (D82).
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
    let right = Layout::vertical([
        Constraint::Percentage(41),
        Constraint::Fill(1),
        Constraint::Length(left[1].height),
    ])
    .split(columns[2]);

    HomeLayout {
        tree: left[0],
        tools: left[1],
        watched: middle[0],
        monitor: middle[1],
        git_status: right[0],
        git_log: right[1],
        shortcuts: right[2],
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

/// How many body rows the translator's shortcut footer takes.
const FOOTER_ROWS: u16 = 2;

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
    draw_shortcut_guide(frame, layout.shortcuts, app);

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
            let heights: Vec<usize> = app
                .watched
                .iter()
                .map(|path| watched_height(path, &app.watch_root, list.width, app))
                .collect();
            let offset = line_offset(app.watched_selected, app.watched_offset, &heights, height);
            app.watched_offset = offset;

            let mut lines = Vec::new();
            for (index, path) in app.watched.iter().enumerate() {
                lines.extend(watched_lines(
                    path,
                    &app.watch_root,
                    list.width,
                    app.watched_changes.get(path).copied(),
                    index == app.watched_selected,
                ));
            }

            lines.into_iter().skip(offset).take(height).collect()
        }
    };

    frame.render_widget(Paragraph::new(lines), list);
}

/// The marker, if any, drawn before a watched path (D79).
fn watched_marker(mark: Option<ChangeMark>) -> (&'static str, Style) {
    match mark {
        Some(ChangeMark::Modified) => ("● M ", Style::new().fg(Color::Yellow)),
        Some(ChangeMark::Created) => ("● N ", Style::new().fg(Color::Green)),
        None => ("", Style::new()),
    }
}

/// The relative path and the marker prefix of one watched row.
fn watched_parts(path: &Path, root: &Path, mark: Option<ChangeMark>) -> (String, String) {
    let relative = path.strip_prefix(root).unwrap_or(path);
    let (marker, _) = watched_marker(mark);
    (marker.to_owned(), single_line(&relative.to_string_lossy()))
}

/// Wraps `text` into at most `max_lines` lines of `avail` characters, ending
/// the last one with an ellipsis when it does not fit (D80).
fn wrap_watched(text: &str, avail: usize, max_lines: usize) -> Vec<String> {
    let width = avail.max(1);
    let characters: Vec<char> = text.chars().collect();
    let mut lines = Vec::new();
    let mut start = 0;

    while start < characters.len() && lines.len() < max_lines {
        let end = (start + width).min(characters.len());
        let mut chunk: String = characters[start..end].iter().collect();

        if end < characters.len() && lines.len() + 1 == max_lines {
            chunk.pop();
            chunk.push('…');
            lines.push(chunk);
            break;
        }

        lines.push(chunk);
        start = end;
    }

    if lines.is_empty() {
        lines.push(String::new());
    }

    lines
}

fn watched_height(path: &Path, root: &Path, width: u16, app: &App) -> usize {
    let mark = app.watched_changes.get(path).copied();
    let (marker, _) = watched_parts(path, root, mark);
    let cursor = 2;
    let avail = usize::from(width).saturating_sub(cursor + marker.chars().count());
    wrap_watched(&watched_parts(path, root, mark).1, avail, 3).len()
}

/// Builds the one to three rendered lines of a watched row (R35, AC-40).
fn watched_lines(
    path: &Path,
    root: &Path,
    width: u16,
    mark: Option<ChangeMark>,
    selected: bool,
) -> Vec<Line<'static>> {
    let (marker, marker_style) = watched_marker(mark);
    let (_, text) = watched_parts(path, root, mark);
    let cursor = if selected { "› " } else { "  " };
    let style = if selected {
        Style::new().add_modifier(Modifier::REVERSED)
    } else {
        Style::new()
    };
    let indent = " ".repeat(2 + marker.chars().count());
    let avail = usize::from(width).saturating_sub(2 + marker.chars().count());
    let chunks = wrap_watched(&text, avail, 3);

    chunks
        .into_iter()
        .enumerate()
        .map(|(index, chunk)| {
            if index == 0 {
                return Line::from(vec![
                    Span::styled(cursor, style),
                    Span::styled(marker, marker_style.patch(style)),
                    Span::styled(chunk, style),
                ]);
            }

            Line::from(Span::styled(format!("{indent}{chunk}"), style))
        })
        .collect()
}

/// Returns the first rendered line to show so the selected row stays visible.
fn line_offset(selected: usize, current: usize, heights: &[usize], height: usize) -> usize {
    if height == 0 || heights.is_empty() {
        return 0;
    }

    let start: usize = heights.iter().take(selected).sum();
    let selected_height = heights.get(selected).copied().unwrap_or(1);
    let total: usize = heights.iter().sum();
    let max = total.saturating_sub(height);
    let mut offset = current.min(max);

    if start < offset {
        offset = start;
    } else if start + selected_height > offset + height {
        offset = (start + selected_height).saturating_sub(height);
    }

    offset.min(max)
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

/// The surface whose keys the guide describes for the current frame (D83).
fn guide_surface(app: &App) -> Surface {
    match app.modal {
        Modal::Diff => Surface::Diff,
        Modal::Translator if app.translator.list.is_some() => Surface::LanguageList,
        Modal::Translator => Surface::Translator,
        Modal::Home if app.prompt.is_some() => Surface::Prompt,
        Modal::Home => match app.focus {
            Pane::Tree => Surface::Tree,
            Pane::Watched => Surface::Watched,
            Pane::Tools => Surface::Tools,
            Pane::GitStatus => Surface::GitStatus,
            Pane::GitLog => Surface::GitLog,
        },
    }
}

fn draw_shortcut_guide(frame: &mut Frame, area: Rect, app: &App) {
    if area.width < 14 || area.height < 3 {
        return;
    }

    let (context, shortcuts) = guide_surface(app).guide();
    let block = panel_block(format!(" Shortcuts — {context} "), false);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.width == 0 || inner.height == 0 {
        return;
    }

    let lines = shortcut_lines(shortcuts, inner.width, usize::from(inner.height));
    frame.render_widget(Paragraph::new(lines), inner);
}

/// Lays the entries out in two compact columns when the width allows, one
/// otherwise (D82, AC-42).
fn shortcut_lines(shortcuts: &[Shortcut], width: u16, height: usize) -> Vec<Line<'static>> {
    let entries: Vec<String> = shortcuts
        .iter()
        .map(|item| format!("{} {}", item.key, item.action))
        .collect();

    if width < 34 || entries.len() < 4 {
        return entries
            .into_iter()
            .take(height)
            .map(|entry| Line::from(fit(&entry, usize::from(width))))
            .collect();
    }

    let column = usize::from(width) / 2;
    let half = entries.len().div_ceil(2);
    (0..half.min(height))
        .map(|index| {
            let left = fit(&entries[index], column.saturating_sub(1));
            let right = entries
                .get(index + half)
                .map_or_else(String::new, |entry| fit(entry, column.saturating_sub(1)));
            Line::from(format!("{left:<column$}{right}"))
        })
        .collect()
}

/// Truncates `text` to `width` characters without splitting a grapheme group
/// in the middle of a multi-byte character.
fn fit(text: &str, width: usize) -> String {
    text.chars().take(width).collect()
}

fn draw_translator(frame: &mut Frame, area: Rect, app: &mut App) {
    let modal = modal_area(area);
    if modal.width < 20 || modal.height < 6 {
        return;
    }

    frame.render_widget(Clear, modal);
    let outer = surface_block(Some(" [ESC] - Close ".to_owned()))
        .title_bottom(Line::from(format!(" engine: {} ", app.engine)));
    frame.render_widget(outer, modal);

    let (left, right) = translator_panels(modal);

    draw_source_panel(frame, left, app);
    draw_result_panel(frame, right, app);
    draw_footer(frame, modal, left);

    if app.translator.list.is_some() {
        draw_language_overlay(frame, modal, left, app);
    }
}

/// Draws the translator's permanent key footer (D73, AC-32).
///
/// The two rows sit at the bottom of the panel bodies. A language list drawn
/// afterwards covers them, because the list owns the modal while it is open.
fn draw_footer(frame: &mut Frame, modal: Rect, panel: Rect) {
    let body = panel_body(panel);
    if body.height < FOOTER_ROWS || modal.width < 4 {
        return;
    }

    let area = Rect::new(
        modal.x.saturating_add(1),
        body.bottom().saturating_sub(FOOTER_ROWS),
        modal.width.saturating_sub(2),
        FOOTER_ROWS,
    );
    let lines = [
        "Enter translate   ESC close   Alt+V paste   Alt+Y copy",
        "Alt+S source   Alt+T target   Ctrl+U clear   Ctrl+C quit",
    ]
    .map(|line| Line::from(Span::styled(line, dim_surface_style())));

    frame.render_widget(Paragraph::new(lines.to_vec()), area);
}

/// Returns the body without the rows the footer occupies.
fn body_without_footer(panel: Rect) -> Rect {
    let body = panel_body(panel);
    Rect::new(
        body.x,
        body.y,
        body.width,
        body.height.saturating_sub(FOOTER_ROWS),
    )
}

fn draw_source_panel(frame: &mut Frame, panel: Rect, app: &App) {
    let block = surface_block(None);
    let inner = block.inner(panel);
    frame.render_widget(block, panel);

    if inner.height >= 1 {
        frame.render_widget(
            Paragraph::new(two_column("Original", "[Alt+V] Paste here", inner.width))
                .style(surface_style()),
            row(inner, 0),
        );
    }
    if inner.height >= 2 {
        frame.render_widget(
            Paragraph::new(Line::from(format!(
                "Source: {}",
                language_header(&app.source)
            )))
            .style(surface_style()),
            row(inner, 1),
        );
    }

    let body = body_without_footer(panel);
    if body.height == 0 {
        return;
    }

    let lines = input_lines(app);
    frame.render_widget(
        Paragraph::new(lines)
            .style(surface_style())
            .wrap(Wrap { trim: false }),
        body,
    );
}

/// Builds the input body, with the software cursor when it is visible (D74).
fn input_lines(app: &App) -> Vec<Line<'static>> {
    let showing_cursor = app.translator.list.is_none() && app.translator.cursor_on;
    let reverse = Style::new().add_modifier(Modifier::REVERSED);

    if app.translator.input.is_empty() {
        let placeholder = "Write or paste here".to_owned();
        if !showing_cursor {
            return message_lines(&placeholder);
        }
        return vec![Line::from(vec![
            Span::styled(" ", reverse),
            Span::styled(placeholder, dim_style()),
        ])];
    }

    let mut lines: Vec<Line<'static>> = app
        .translator
        .input
        .lines()
        .map(|line| Line::from(external_text(line)))
        .collect();
    if lines.is_empty() {
        lines.push(Line::from(String::new()));
    }
    if showing_cursor && let Some(last) = lines.last_mut() {
        last.spans.push(Span::styled(" ", reverse));
    }
    lines
}

fn draw_result_panel(frame: &mut Frame, panel: Rect, app: &App) {
    let block = surface_block(None);
    let inner = block.inner(panel);
    frame.render_widget(block, panel);

    if inner.height >= 1 {
        frame.render_widget(
            Paragraph::new(two_column("Result", "[Alt+Y] Copy all", inner.width))
                .style(surface_style()),
            row(inner, 0),
        );
    }
    if inner.height >= 2 {
        frame.render_widget(
            Paragraph::new(Line::from(format!(
                "Target: {}",
                language_header(&app.target)
            )))
            .style(surface_style()),
            row(inner, 1),
        );
    }

    let body = body_without_footer(panel);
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

    frame.render_widget(
        Paragraph::new(lines)
            .style(surface_style())
            .wrap(Wrap { trim: false }),
        body,
    );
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
    let block = surface_block(Some(title.to_owned()));
    let inner = block.inner(overlay);
    frame.render_widget(block, overlay);

    let Some(list) = app.translator.list.as_ref() else {
        return;
    };

    let filter = Rect::new(inner.x, inner.y, inner.width, 1);
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            format!("> {}", list.filter()),
            Style::new().fg(SURFACE_FG).add_modifier(Modifier::BOLD),
        )))
        .style(surface_style()),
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

    frame.render_widget(Paragraph::new(lines).style(surface_style()), list_area);

    if let Some(bar) = scrollbar {
        let buffer = frame.buffer_mut();
        let x = list_area.right().saturating_sub(1);
        for row in 0..bar.track_len {
            let symbol = if row >= bar.thumb_start && row < bar.thumb_start + bar.thumb_len {
                "█"
            } else {
                "│"
            };
            buffer.set_stringn(x, list_area.y + row as u16, symbol, 1, dim_surface_style());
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
    let block = surface_block(Some(title));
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

    frame.render_widget(Paragraph::new(visible).style(surface_style()), inner);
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

    let block = surface_block(Some(format!(" {} ", prompt.label)));
    let inner = block.inner(rect);
    frame.render_widget(block, rect);
    frame.render_widget(
        Paragraph::new(Line::from(format!("{}█", single_line(&prompt.buffer))))
            .style(surface_style()),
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

fn diff_lines(diff: &Diff) -> Vec<Line<'static>> {
    let mut lines = Vec::new();

    for hunk in &diff.hunks {
        lines.push(Line::from(Span::styled(
            single_line(&hunk.header),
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

/// The base style of every overlapping surface (D75).
fn surface_style() -> Style {
    Style::new().bg(SURFACE_BG).fg(SURFACE_FG)
}

/// The dim variant used for hints inside a surface.
fn dim_surface_style() -> Style {
    Style::new().fg(SURFACE_FG).add_modifier(Modifier::DIM)
}

/// An opaque bordered block; `title`, when present, goes on the top border.
fn surface_block(title: Option<String>) -> Block<'static> {
    let block = Block::bordered()
        .style(surface_style())
        .border_style(Style::new().fg(SURFACE_BORDER));

    match title {
        Some(title) => block.title_top(Line::from(title)),
        None => block,
    }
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

    fn has_foreground(buffer: &Buffer, symbol: &str, foreground: Color) -> bool {
        let area = *buffer.area();
        (area.y..area.bottom()).any(|y| {
            (area.x..area.right()).any(|x| {
                buffer
                    .cell(Position::new(x, y))
                    .is_some_and(|cell| cell.symbol() == symbol && cell.fg == foreground)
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
            text.contains("Result"),
            "the result title is hidden:\n{text}"
        );
        assert!(
            text.contains("Target:"),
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

    /// Returns whether every cell of `area` satisfies `rule`.
    fn every_cell(buffer: &Buffer, area: Rect, rule: impl Fn(Color) -> bool) -> bool {
        (area.y..area.bottom()).all(|y| {
            (area.x..area.right()).all(|x| {
                buffer
                    .cell(Position::new(x, y))
                    .is_some_and(|cell| rule(cell.bg))
            })
        })
    }

    #[test]
    fn should_paint_the_translator_modal_with_the_surface_background() {
        // Arrange
        let mut app = app_at("/repo");
        app.modal = Modal::Translator;
        let area = Rect::new(0, 0, 120, 40);
        let modal = modal_area(area);

        // Act
        let buffer = render(&mut app, 120, 40);

        // Assert
        assert!(
            every_cell(&buffer, inset(modal, 1), |bg| bg == SURFACE_BG),
            "the translator modal is transparent"
        );
    }

    #[test]
    fn should_paint_the_language_list_with_the_surface_background() {
        // Arrange
        let mut app = app_at("/repo");
        app.modal = Modal::Translator;
        let target = app.target.clone();
        app.translator.list = Some(LanguageListState::new(LanguageSlot::Target, &target));
        let modal = modal_area(Rect::new(0, 0, 120, 40));
        let (left, _) = translator_panels(modal);
        let overlay = language_overlay(modal, left);

        // Act
        let buffer = render(&mut app, 120, 40);

        // Assert
        assert!(
            every_cell(&buffer, inset(overlay, 1), |bg| bg == SURFACE_BG),
            "the language list is transparent"
        );
    }

    #[test]
    fn should_paint_the_folder_prompt_with_the_surface_background() {
        // Arrange
        let mut app = app_at("/repo");
        app.prompt = Some(Prompt {
            label: "New watched folder".to_owned(),
            buffer: String::new(),
        });
        let rect = Rect::new(28, 18, 64, 3);

        // Act
        let buffer = render(&mut app, 120, 40);

        // Assert
        assert!(
            every_cell(&buffer, inset(rect, 1), |bg| bg == SURFACE_BG),
            "the prompt is transparent"
        );
    }

    #[test]
    fn should_put_the_full_path_in_the_diff_title() {
        // Arrange
        let mut app = app_at("/repo");
        app.modal = Modal::Diff;
        app.diff = Some(DiffState::Empty {
            path: PathBuf::from("/repo/deep/inside/file.txt"),
        });

        // Act
        let text = buffer_text(&render(&mut app, 120, 40));

        // Assert
        assert!(text.contains("Diff — /repo/deep/inside/file.txt"), "{text}");
    }

    #[test]
    fn should_paint_the_diff_overlay_with_the_surface_background() {
        // Arrange
        let mut app = app_at("/repo");
        app.modal = Modal::Diff;
        app.diff = Some(DiffState::Empty {
            path: PathBuf::from("/repo/a.txt"),
        });
        let area = Rect::new(0, 0, 120, 40);

        // Act
        let buffer = render(&mut app, 120, 40);

        // Assert
        assert!(
            every_cell(&buffer, inset(area, 1), |bg| {
                matches!(bg, SURFACE_BG | ADDED_BG | REMOVED_BG)
            }),
            "the diff overlay is transparent"
        );
    }

    #[test]
    fn should_show_the_full_translator_footer_when_the_modal_is_narrow() {
        // Arrange
        let mut app = app_at("/repo");
        app.modal = Modal::Translator;

        // Act
        let small = buffer_text(&render(&mut app, 80, 24));
        let large = buffer_text(&render(&mut app, 120, 40));

        // Assert
        for text in [&small, &large] {
            for hint in [
                "Enter translate",
                "ESC close",
                "Alt+V paste",
                "Alt+Y copy",
                "Alt+S source",
                "Alt+T target",
                "Ctrl+U clear",
                "Ctrl+C quit",
            ] {
                assert!(text.contains(hint), "missing {hint:?} in:\n{text}");
            }
        }
    }

    #[test]
    fn should_omit_pane_numbers_from_the_translator_headers() {
        // Arrange
        let mut app = app_at("/repo");
        app.modal = Modal::Translator;

        // Act
        let text = buffer_text(&render(&mut app, 120, 40));

        // Assert: the numbers belong to the home panes (D85, AC-45).
        assert!(text.contains("Original"), "missing the source title");
        assert!(text.contains("Result"), "missing the result title");
        assert!(
            !text.contains("[1] - Original"),
            "the source title still carries a pane number"
        );
        assert!(
            !text.contains("[2] - Result"),
            "the result title still carries a pane number"
        );
    }

    #[test]
    fn should_label_copy_as_alt_y_in_the_result_panel() {
        // Arrange
        let mut app = app_at("/repo");
        app.modal = Modal::Translator;

        // Act
        let text = buffer_text(&render(&mut app, 120, 40));

        // Assert
        assert!(text.contains("[Alt+Y] Copy all"), "missing the copy label");
        assert!(
            !text.contains("[Y] Copy all"),
            "the old label is still there"
        );
    }

    #[test]
    fn should_blink_the_cursor_when_half_a_second_passes() {
        // Arrange
        let mut app = app_at("/repo");
        app.modal = Modal::Translator;
        let modal = modal_area(Rect::new(0, 0, 120, 40));
        let (left, _) = translator_panels(modal);
        let body = panel_body(left);

        // Act
        app.translator.cursor_on = true;
        let visible = render(&mut app, 120, 40);
        app.translator.cursor_on = false;
        let hidden = render(&mut app, 120, 40);

        // Assert
        let cursor = Position::new(body.x, body.y);
        assert!(
            visible
                .cell(cursor)
                .is_some_and(|cell| cell.modifier.contains(Modifier::REVERSED)),
            "the cursor is not drawn at the placeholder"
        );
        assert!(
            !hidden
                .cell(cursor)
                .is_some_and(|cell| cell.modifier.contains(Modifier::REVERSED)),
            "the cursor did not blink off"
        );
    }

    #[test]
    fn should_put_the_cursor_after_the_last_character_when_the_input_has_text() {
        // Arrange
        let mut app = app_at("/repo");
        app.modal = Modal::Translator;
        app.translator.cursor_on = true;
        app.translator.input = "olá".to_owned();
        let modal = modal_area(Rect::new(0, 0, 120, 40));
        let (left, _) = translator_panels(modal);
        let body = panel_body(left);

        // Act
        let buffer = render(&mut app, 120, 40);

        // Assert: three characters plus the cursor cell, and no reversed cell
        // before the text.
        let cursor = Position::new(body.x + 3, body.y);
        assert!(
            buffer
                .cell(cursor)
                .is_some_and(|cell| cell.modifier.contains(Modifier::REVERSED)),
            "the cursor is not at the end of the text"
        );
        assert!(
            !buffer
                .cell(Position::new(body.x, body.y))
                .is_some_and(|cell| cell.modifier.contains(Modifier::REVERSED)),
            "the cursor is drawn before the text"
        );
    }

    #[test]
    fn should_hide_the_cursor_when_the_language_list_is_open() {
        // Arrange
        let mut app = app_at("/repo");
        app.modal = Modal::Translator;
        app.translator.cursor_on = true;
        let target = app.target.clone();
        app.translator.list = Some(LanguageListState::new(LanguageSlot::Target, &target));
        let modal = modal_area(Rect::new(0, 0, 120, 40));
        let (left, _) = translator_panels(modal);
        let body = panel_body(left);

        // Act
        let buffer = render(&mut app, 120, 40);

        // Assert
        assert!(
            !buffer
                .cell(Position::new(body.x, body.y))
                .is_some_and(|cell| cell.modifier.contains(Modifier::REVERSED)),
            "the cursor is drawn while the list owns the modal"
        );
    }

    fn line_with<'a>(text: &'a str, needle: &str) -> Option<&'a str> {
        text.lines().find(|line| line.contains(needle))
    }

    #[test]
    fn should_show_the_shortcut_guide_for_the_focused_pane() {
        // Arrange
        let mut app = app_at("/repo");
        app.focus = Pane::Watched;

        // Act
        let text = buffer_text(&render(&mut app, 120, 40));

        // Assert
        assert!(
            text.contains("Shortcuts — Watched files"),
            "the guide does not follow the focused pane:\n{text}"
        );
        assert!(text.contains("folder"));
    }

    #[test]
    fn should_follow_the_overlay_when_one_owns_the_keyboard() {
        // Arrange: a home screen first, so the transition is observable.
        let mut app = app_at("/repo");
        app.focus = Pane::GitStatus;

        // Assert
        assert_eq!(guide_surface(&app), Surface::GitStatus);

        // Act: the diff overlay.
        app.modal = Modal::Diff;

        // Assert
        assert_eq!(guide_surface(&app), Surface::Diff);

        // Act: the translator, then its language list.
        app.modal = Modal::Translator;
        assert_eq!(guide_surface(&app), Surface::Translator);
        let target = app.target.clone();
        app.translator.list = Some(LanguageListState::new(LanguageSlot::Target, &target));

        // Assert
        assert_eq!(guide_surface(&app), Surface::LanguageList);

        // Act: closing the list and the modal restores the pane.
        app.translator.list = None;
        app.modal = Modal::Home;

        // Assert
        assert_eq!(guide_surface(&app), Surface::GitStatus);
    }

    #[test]
    fn should_lay_the_shortcut_guide_out_in_two_columns_when_it_is_wide() {
        // Arrange
        let mut app = app_at("/repo");

        // Act
        let text = buffer_text(&render(&mut app, 120, 40));

        // Assert
        let line = line_with(&text, "↑ ↓ move").expect("the move entry is missing");
        assert!(
            line.contains("Home End"),
            "the second column is missing:\n{line}"
        );
    }

    #[test]
    fn should_lay_the_shortcut_guide_out_in_one_column_when_it_is_narrow() {
        // Arrange
        let mut app = app_at("/repo");

        // Act
        let text = buffer_text(&render(&mut app, 80, 24));

        // Assert
        let line = line_with(&text, "↑ ↓ move").expect("the move entry is missing");
        assert!(
            !line.contains("Home End"),
            "the guide stayed in two columns:\n{line}"
        );
        assert!(text.contains("fold"));
    }

    #[test]
    fn should_give_the_shortcut_guide_the_tools_height_at_both_sizes() {
        // Arrange
        let sizes = [(120, 40), (80, 24)];

        // Act and Assert
        for (width, height) in sizes {
            let layout = home(Rect::new(0, 0, width, height));
            assert_eq!(layout.shortcuts.height, layout.tools.height);
            assert_eq!(layout.shortcuts.height, layout.monitor.height);
            assert!(!overlaps(layout.shortcuts, layout.git_log));
        }
    }

    #[test]
    fn should_show_the_shortcut_guide_below_the_git_log_at_both_sizes() {
        // Arrange
        let mut app = app_at("/repo");

        // Act
        let large = buffer_text(&render(&mut app, 120, 40));
        let small = buffer_text(&render(&mut app, 80, 24));

        // Assert
        for text in [&large, &small] {
            assert!(text.contains("Shortcuts — File tree"), "{text}");
        }
    }

    #[test]
    fn should_render_a_long_watched_path_in_at_most_three_lines() {
        // Arrange
        let mut app = app_at("/repo");
        let deep = format!("/repo/{}", "segment/".repeat(20) + "file.rs");
        app.watched = vec![PathBuf::from(&deep)];
        app.watched_state = LoadState::Ready(());

        // Act
        let text = buffer_text(&render(&mut app, 120, 40));

        // Assert
        let wrapped: Vec<&str> = text
            .lines()
            .filter(|line| line.contains("segment/"))
            .collect();
        assert_eq!(wrapped.len(), 3, "expected three wrapped lines:\n{text}");
        assert!(
            wrapped[2].contains('…'),
            "the third line is not truncated:\n{}",
            wrapped[2]
        );
    }

    #[test]
    fn should_mark_a_modified_watched_file_in_yellow() {
        // Arrange
        let mut app = app_at("/repo");
        let path = PathBuf::from("/repo/src/main.rs");
        app.watched = vec![path.clone()];
        app.watched_state = LoadState::Ready(());
        app.watched_changes.insert(path, ChangeMark::Modified);

        // Act
        let buffer = render(&mut app, 120, 40);
        // Assert
        assert!(has_foreground(&buffer, "●", Color::Yellow));
        assert!(has_foreground(&buffer, "M", Color::Yellow));
        assert!(
            buffer_text(&buffer).contains("src/main.rs"),
            "the path is not relative"
        );
    }

    #[test]
    fn should_mark_a_created_watched_file_in_green() {
        // Arrange
        let mut app = app_at("/repo");
        let path = PathBuf::from("/repo/src/new.rs");
        app.watched = vec![path.clone()];
        app.watched_state = LoadState::Ready(());
        app.watched_changes.insert(path, ChangeMark::Created);

        // Act
        let buffer = render(&mut app, 120, 40);

        // Assert
        assert!(has_foreground(&buffer, "●", Color::Green));
        assert!(has_foreground(&buffer, "N", Color::Green));
    }
}
