# Design — Robin

## Figma

| Name | Link | Scope | Status |
| --- | --- | --- | --- |
| None. | | | |

## Decisions

### D-01 — Home layout: three columns and seven blocks

- Date: 2026-11-30
- Status: active
- Context: the product is a workbench over one repository, and every block has to stay visible while the user moves between them.
- Decision: three columns — tree and watched files on the left, tools and the system monitor in the middle, git status and git log on the right — with the contextual shortcut guide below git log. Numbered blocks are `1`–`5`; the monitor and the guide are unkeyed because they have no actions.
- Rationale: the layout matches the reading order of the work loop (folder → file → diff/translate) and keeps every pane on screen at 120×40, which a dashboard with tabs would not.
- Alternatives considered: a tabbed workbench (hides the watched folder while translating); a single-column stack (breaks the 80×24 minimum); a floating inspector (would need a second surface for the guide).

### D-02 — One opaque surface for every overlay

- Date: 2026-12-02
- Status: active
- Context: the design shows translucent cards, but only some terminals can paint an in-grid background image, and three modals each inventing a palette drift apart.
- Decision: every overlay paints its whole interior with `Rgb(35, 43, 54)` on `Rgb(220, 227, 236)`, with a `Rgb(76, 90, 110)` border. The diff keeps its own added/removed tints and glyphs.
- Rationale: one surface separates an overlay from the home screen at a glance and makes "the modal owns the keyboard" visible without animation.
- Alternatives considered: per-modal palettes (drift, no shared language); true translucency (unsupported by most terminals); a dimmed backdrop (costs a full redraw and hides the live panes).

### D-03 — Focus is a border and a title, never only a colour

- Date: 2026-12-02
- Status: active
- Context: six blocks fit on one screen and the keyboard only talks to one of them.
- Decision: the focused pane gets a brighter border and a marked title; the shortcut guide repeats the focused surface's name. Selection inside a pane uses the same non-colour rule.
- Rationale: a colour-only focus cue is unreadable on a monochrome theme and invisible to a colour-blind user.
- Alternatives considered: colour-only highlight (fails on monochrome terminals); a separate focus bar (costs a row the 80×24 budget does not have).

### D-04 — Translator modal: two panels, permanent footer, software cursor

- Date: 2026-12-02
- Status: active
- Context: translation is one tool inside the workbench, and its keys must be discoverable without a help screen.
- Decision: the modal has one input panel (`Original`) and one output panel (`Result`), a permanent two-row footer listing every bound key, and a software block cursor that blinks at 500 ms — at the placeholder when the input is empty, at the end of the text otherwise, and hidden while the language list is open.
- Rationale: two rows fit at 80×24 and leave both panels usable; a software cursor avoids toggling terminal state on every modal and still signals "type here".
- Alternatives considered: a hidden help screen (discovers nothing); the terminal cursor toggled per modal (flicker, extra terminal state); a one-row footer (clips the key set at 80×24).

### D-05 — Language list sized by the modal, with a scrollbar

- Date: 2026-12-02
- Status: active
- Context: the list holds 159 entries and the modal has a fixed height; a fixed list box either wastes space at 120×40 or clips at 80×24.
- Decision: the list is anchored below the modal's header row and its height is `modal_height − 4` (floor 5 rows), never a fixed box. It opens scrolled to the current value and draws a scrollbar whenever the filtered set exceeds the visible rows.
- Rationale: the panel labels stay visible, every row stays selectable, and a scrollbar is the only honest signal that 140 entries are off-screen.
- Alternatives considered: a full-screen list (loses the result being edited); a fixed 432-px box from the design (clips at 80×24); no scrollbar (looks complete while hiding most of the list).

### D-06 — Translator actions are chords; panels carry no pane numbers

- Date: 2026-12-08
- Status: active
- Context: the modal is a text field, and its headers reused the home pane numbers.
- Decision: `Alt+S` source, `Alt+T` target, `Alt+V` paste, `Alt+Y` copy (plus `Ctrl+Y` and `Ctrl+V`). Plain `v`, `y`, `s`, and `t` always type, with no empty-input special case, and only the Alt form opens a language list. The panels are titled `Original` and `Result` without a digit prefix, and the language rows carry no key hint.
- Rationale: a sentence can start with any of those letters, so a plain letter must never be a command; `[1]`/`[2]` on a two-panel modal imply a navigation that does not exist; and `[Alt+T] Target: Portuguese (Brazilian)` is 39 cells, wider than the 35-cell panel at 80×24.
- Alternatives considered: plain keys while the input is empty (kept two meanings for one key and still lost the first letter); `Ctrl+S`/`Ctrl+T` as the only chords (`Ctrl+S` is terminal flow control); a shorter label with a language abbreviation (invents a name the tool never reported).

### D-07 — Changed watched rows carry a marker and a wrapped relative path

- Date: 2026-12-03
- Status: active
- Context: the watched folder can sit outside the repository, so an absolute path spends the whole row width on a prefix, and a refresh must show what changed since the user last looked.
- Decision: a row shows its path relative to the watched root, wrapped to at most three lines with the cursor on the first line and `…` on the third if it still does not fit. A change since the last selection adds `● M` (yellow) or `● N` (green), cleared when the row is selected or opened. The full path stays in the diff title.
- Rationale: the marker answers "what changed" without a time column, and three lines are the most a row can take while every row stays selectable.
- Alternatives considered: an absolute path (unreadable at 80 columns); a `HH:MM` column (costs the width the wrap needs); colour-only marking (violates D-03).

### D-08 — Diff overlay keeps glyphs and states its limits

- Date: 2026-12-03
- Status: active
- Context: a diff is the artifact the user will commit, so a silently truncated or mis-coloured one is worse than none.
- Decision: `+` and `-` lines keep their glyph and get distinct backgrounds; the overlay scrolls by line, page, and edge; above 2 MiB or 20,000 lines, or for a binary file, it shows an explicit state instead of a partial diff.
- Rationale: glyph plus background survives a monochrome theme, and an explicit limit tells the user to fall back to `git diff` instead of reviewing half a patch.
- Alternatives considered: colour-only tinting (loses meaning without colour); silent truncation (a wrong review); delegating to `$PAGER` (leaves the app and its keyboard model).

### D-09 — Errors are first-class pane states

- Date: 2026-12-03
- Status: active
- Context: a missing tool, a rejected folder, and a rate limit all happen during normal use, and a modal per error would interrupt the work loop.
- Decision: seven named states — not a repository, empty folder, watch limit, `trans` missing, rate limited, timeout, clipboard unavailable — are rendered inside the affected pane or modal, each with a cause and a next action. They never replace the whole screen.
- Rationale: the rest of the workbench keeps working, so the failure of one block must not become the failure of the app.
- Alternatives considered: a global error banner (hides which block failed); exit on first error (throws away a working session); a toast that disappears (the next action would be lost).

### D-10 — Dependency rule: ports in `core`, I/O in `adapters`

- Date: 2026-12-03
- Status: active
- Context: the repository rule requires the domain layer to be free of I/O and every deviation to be recorded here.
- Decision: `core` holds domain types and ports and imports no I/O crate; `adapters` implements git, `trans`, `notify`, `arboard`, `sysinfo`, and the filesystem; `tui` owns the state machine and rendering; `robin` owns the CLI and composition. No deviation from SOLID or the dependency rule is recorded.
- Rationale: the compiler enforces the boundary instead of a review comment, and the headless state machine stays testable without a terminal.
- Alternatives considered: a single crate with modules (the boundary would be a convention); traits in the adapters (would invert the dependency).
