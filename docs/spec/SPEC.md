# Robin — Specification

**Status:** approved
**Approved:** 2026-12-08 (revision 4; revision 3 on 2026-12-07; revision 2 on 2026-12-02; revision 1 on 2026-12-01)
**Last updated:** 2026-12-08

## 1. Problem

Working in a repository from a terminal means juggling panes that never see each other: a file browser, an editor, a translator in a browser tab, a git client, and a system monitor. The information that matters — what changed on disk, what the diff is, what the branch is, what the machine is doing — is scattered across tools that each cost a context switch.

Robin puts those surfaces in one terminal window: the repository on the left, the files under watch in the middle, git and machine state on the right, and a translator and a diff overlay that open over the whole thing without leaving the keyboard.

Two failures make that promise fragile in practice: panes that only reflect disk and git state after a restart, and keys that can only be learned by trial and error. Revision 3 treats liveness and in-app discoverability as part of the product, not as polish.

**Design reference:** [Robin — Figma](https://www.figma.com/design/5GWJWOfktSgpkHQHehPTuf/Robin?node-id=0-1) (8 frames, 1280×832) — a guide, not a contract (D70).

## 2. Users and use cases

| User | Situation | Must accomplish |
| --- | --- | --- |
| Developer working in a repository (primary) | Terminal open inside a git repository, files changing on disk while a task is in progress | See what changed, open it, read the diff, translate a piece of text, keep git and machine context visible |
| Developer reviewing someone else's change (secondary) | A branch or working tree changed; needs to read the diff | Open the changed file, read added/removed lines, confirm nothing unexpected changed |

Primary environment: Linux, a modern truecolor terminal, a local git repository.

## 3. Goals

- One terminal surface covers *find → watch → open → diff → translate → copy* without leaving the app.
- Every pane — tree, watched files, git status, git log, monitor — reflects changes without a restart.
- The keys for the active surface are visible in the app, so no operation depends on trial and error.
- Git status and git log are visible as context, read-only, never a source of accidental writes.
- The app starts fast enough to feel like a shell command, not an application.

## 4. Non-goals

- Not a text editor: Robin never modifies file content in v1.
- Not a git client: git panes display output; no staging, committing, branching, pushing, or history rewriting.
- No interactive drill-down or "creative actions" in the git panes (no diff-by-commit, no file history navigation) in v1.
- No cloud service, account system, sync, or shared translation memory operated by Robin.
- No plugin platform, no project scaffolding, no CI integration.
- No multi-user, multi-tenant, or remote-repository mode.
- No mobile, web, or GUI build.
- No file parsing: v1 does not understand keys, values, or any file format.
- No full-screen help browser, searchable command palette, or tutorial: the shortcut guide is contextual and bounded by its pane.

## 5. Scope

### MVP

| Pane | Key | Content |
| --- | --- | --- |
| File tree | `[1]` | Repository tree, expand/collapse, open a file; live-updating, preserving collapsed folders, selection, and scroll |
| Watched files | `[2]` | **Every file** under the watched folder, live-updating; changed rows carry a persistent marker; paths are shown relative to the watched root and wrap to at most 3 lines; `[A]` re-points the watched root by absolute or relative path |
| Tools | `[3]` | `[A] Translator` active; `[B]`–`[E]` visible as disabled future options |
| Git status | `[4]` | `git status --short --branch` output, read-only, live-updating |
| Git log | `[5]` | `git log --oneline -n 50` output, read-only, live-updating |
| Shortcut guide | — (no key) | Contextual keys for the active surface; third column, below Git log, at the height of Tools and the system monitor |
| System monitor | — (no key) | CPU / GPU / RAM readout, no interaction |
| Diff overlay | `ESC` to close | Full-screen view of one text file on an opaque bluish-gray surface; added lines with faint green background and `+`, removed lines with faint red background and `-` |
| Translator modal | `ESC` to close | `Original` input with a blinking cursor, `Result` output, `Source: English`, `Target: Portuguese (Brazilian)`, `[Alt+V] Paste here`, `[Alt+Y] Copy all`, `[Enter] Translate`, a two-row shortcut footer that lists `Alt+S` and `Alt+T`, and the active engine; opaque bluish-gray surface |
| Language list | `ESC` to close | Overlay opened by `Alt+S` or `Alt+T`; lists all **159** languages reported by `trans -list-all`, each shown as `Portuguese (Brazilian) (pt-BR)`; type to filter, `j`/`k`/arrows to move, `Enter` selects, `ESC` keeps the previous value; anchored below the modal's header row, at most modal height − 4 rows, with a vertical scrollbar whenever the filtered set does not fit; opaque bluish-gray surface |

The shortcut guide and the modal surface are code-first additions; the Figma file follows under D70.

### Later

- Tools `[B]`–`[E]` (undefined in the design; explicitly deferred).
- Any write-back of translated text into files.
- macOS support, if the primary user ever needs it.
- Any file-format awareness (keys/values), if a future tool needs it.
- Configurable key bindings, if the fixed key map ever proves insufficient.

## 6. Functional requirements

| ID | Requirement | Priority |
| --- | --- | --- |
| R1 | Open in the current working directory's git repository and show its tree in `[1]` | must |
| R2 | List **all files** under the watched folder in `[2]`, regardless of extension | must |
| R3 | Update `[2]` when a file under the watched folder is created, changed, or removed | must |
| R4 | `[A]` in `[2]` re-points the watched folder at runtime | must |
| R5 | Open the diff overlay for the selected file | must |
| R6 | Show `git status --short --branch` and current branch in `[4]` | must |
| R7 | Show `git log --oneline -n 50` in `[5]` | must |
| R8 | Show CPU, GPU, and RAM usage, refreshed periodically, with no interaction | must |
| R9 | `[A] Translator` opens a modal with an input and an output region | must |
| R10 | Paste into the input (`[Alt+V] Paste here`) and copy the whole result (`[Alt+Y] Copy all`) via the OS clipboard | must |
| R11 | Translate the input by invoking `translate-shell` (`trans`) and show the result | must |
| R12 | `ESC` closes the diff overlay and the translator modal, returning focus to the home screen | must |
| R13 | Every action in the design is reachable by keyboard alone | must |
| R14 | Git panes never mutate the repository | must |
| R15 | Convert `trans` failures (rate limiting, timeout, missing binary, empty output) into a visible in-modal state, never a crash or a hang | must |
| R16 | Show the active translation engine in the translator modal and allow the engine to be overridden in configuration | must |
| R17 | Never persist translated content to disk, logs, or crash reports | must |
| R18 | Provide independent source (`Alt+S`) and target (`Alt+T`) language selectors in the translator modal, each opening a language list; changing either arms the next translation with that pair | must |
| R19 | List binary or undecodable files in `[2]` but show an explicit "not text" state instead of a diff | should |
| R20 | Sanitize all externally sourced text (file names, git output, diff content, `trans` output) so control characters cannot reach the terminal | must |
| R21 | Enforce size caps: diff ≤ 2 MiB and ≤ 20 000 lines, git output ≤ 1 MiB; beyond either, show a "too large" state instead of truncating silently | must |
| R22 | Render seven named error states (not a repo, empty folder, watch limit, `trans` missing, rate limited, timeout, clipboard unavailable), each with cause and next action | must |
| R23 | Offer the complete set of **159** languages reported by `trans -list-all` (Appendix A), displayed by English name with the code as the value passed to `trans` | must |
| R24 | Invoke `trans` in brief mode (`-b`) on every call; never parse its default verbose output | must |
| R25 | Size the language list from the translator modal — maximum height is the modal height minus 4 rows — never from a fixed design height | must |
| R26 | Draw a vertical scrollbar in the language list whose thumb reflects the filtered set whenever it exceeds the visible rows | must |
| R27 | Show the complete key set of the translator in a two-row footer: `Enter` translate, `ESC` close, `Alt+V` paste, `Alt+Y` copy, `Alt+S` source, `Alt+T` target, `Ctrl+U` clear, `Ctrl+C` quit | must |
| R28 | Bind copy to `Alt+Y` (`Ctrl+Y` also works); plain `y` always types, since D84; remove the `Alt+C` binding; keep `Ctrl+C` as the global quit with exit 130 | must |
| R29 | Draw a software cursor in the translator input, blinking every 500 ms: at the placeholder when the input is empty, at the end of the text when it is not, hidden while the language list is open | must |
| R30 | Paint every overlapping surface (translator, language list, folder prompt, diff overlay) with one opaque bluish-gray background and a contrast-safe foreground and border | must |
| R31 | Refresh `[1]` on filesystem changes under the repository root and on a periodic poll, preserving collapsed folders, selection, and scroll | must |
| R32 | Refresh `[4]` and `[5]` on filesystem changes and on a periodic poll, independently of whether an event falls under the watched root | must |
| R33 | Coalesce refreshes so no two runs overlap, continue refreshing while an overlay is open, and keep the last successful content when a refresh fails | must |
| R34 | Mark a `[2]` row that was modified or created with a persistent marker until the row is selected or opened | must |
| R35 | Render each `[2]` row as its path relative to the watched root, wrapped to at most 3 lines, with an ellipsis on the third line when the path still does not fit | must |
| R36 | Accept relative watched paths in `--watch`, `watch_root`, and the `[A]` prompt, resolved against the repository root, with `~` expanded to the home directory | must |
| R37 | Show a contextual shortcut pane in the third column below Git log, at the height of Tools and the system monitor, listing the active surface's keys in two compact columns (one at narrow widths) | must |

## 7. Non-functional requirements

- **Startup:** cold start to first frame ≤ 150 ms on a warm filesystem.
- **Watch latency:** a change on disk is visible in `[2]` within 300 ms.
- **Liveness:** the tree reflects a create, rename, or delete under the repository root within 1 s when a watch event covers it and within 5 s otherwise; git status and git log reflect a change within 2 s. Overlays never block a refresh.
- **Refresh safety:** at most one tree walk and one git refresh are in flight at a time; a request that arrives while one is running is coalesced, not queued. A failed refresh keeps the last successful content and reports the cause in the status line.
- **Modal surface:** every overlapping surface (translator modal, language list, folder prompt, diff overlay) paints an opaque background `Rgb(35, 43, 54)`, foreground `Rgb(220, 227, 236)`, and border `Rgb(76, 90, 110)`. The diff keeps `+`/`-` glyphs and uses adjusted green/red tints that remain distinct from the surface.
- **Cursor animation:** the translator's software cursor blinks at 500 ms on the existing 250 ms tick; no extra thread and no terminal cursor state change. It is visible at the placeholder when the input is empty, at the end of the text when it is not, and hidden while the language list is open.
- **Watched rendering:** each `[2]` row occupies at most 3 rendered lines; the scroll offset is computed in rendered lines, not entries. A row never pushes another row out of the pane without a scroll affordance.
- **Path resolution:** `--watch`, `watch_root`, and the `[A]` prompt accept relative paths, resolved against the repository root (the start directory when it is not a repository); `~` expands to `$HOME`. `--diagnostics` prints the resolved absolute watch root.
- **Discoverability:** the shortcut guide lists only keys that work in the active surface and omits none of that surface's keys; it is generated from the same key map the input handler uses, so the guide cannot drift from behaviour.
- **Footprint:** idle CPU ≤ 2% of one core; resident memory ≤ 150 MB.
- **Scale:** correct behavior on repositories up to 50 000 files; the tree must not block on full traversal, and every refresh walk runs on the worker, never on the UI thread.
- **Rendering:** truecolor when available; correct layout at ≥ 120×40 cells; usable at 80×24, where the third column still carries Git status, Git log, and the shortcut guide and every block keeps its title plus at least one content row. No key hint is truncated.
- **Offline:** every pane except translation works with no network; translation failure is shown as a state, never as a crash or a hang.
- **External dependency:** translation requires `translate-shell` (`trans`) on `PATH`, which itself needs `gawk` ≥ 4.0 and `bash` or `zsh`. Robin detects it at startup and reports a missing capability instead of failing at first use.
- **Engine behavior:** `trans` is **verbose by default**; every invocation passes `-b` (brief). A call without `-b` is a defect, because the verbose block would break the one-block `Result` panel.
- **Engine reach:** `trans` reaches Google by default, which is intermittently rate limited; the adapter must support an engine override and a bounded total timeout.
- **Languages:** the selector offers the **159** languages of `trans -list-all` (Appendix A), embedded at build time from a committed fixture. Robin never runs `trans -list-all` at runtime; a language is always passed to `trans` by code (`-s <code>` / `-t <code>`).
- **Language overlay sizing:** the list is sized by the modal, not by the design's fixed box. `max_height = modal_height − 4 rows` (the 64 design-px inset at the design's 16-px cell pitch), floored at 5 visible rows; if the modal itself is shorter than 9 rows, the overlay fills it and still scrolls. The cap is a **maximum, not a target**: the list is anchored immediately below the modal's header row so that the `Original`, `Result`, `Source:`, and `Target:` labels stay visible, and it takes the smaller of the cap and the space the anchor leaves. The overlay's own header and scrollbar are never clipped. A vertical scrollbar is drawn inside the overlay's right edge whenever the filtered set exceeds the visible rows.
- **Layout:** must run inside tmux; see Rendering for size guarantees.
- **Privacy:** translated text is never written to disk or to logs; the engine in use is always visible in the modal.
- **Platform:** Linux only (X11 and Wayland). macOS is buildable but untested; Windows native is out of scope.
- **Exit:** `q` exits **0**; `Ctrl-C` exits **130**; a panic exits **101** after restoring the terminal; an unrecoverable startup error exits **1** with a one-line message; a usage error exits **2**. Runtime failures after the first frame never exit.
- **Terminal safety:** a panic hook and SIGINT/SIGTERM/`Ctrl-Z`/`SIGCONT` handlers restore the screen, cursor, and raw mode on every exit path.
- **Logging:** `$XDG_STATE_HOME/robin/robin.log`, plain text, `warn` by default (`ROBIN_LOG` to raise), rotate at 1 MiB keeping 3 files; never contents or translated text.
- **Telemetry:** none. The only network operation is the translation the user asked for.
- **Diagnostics:** `robin --diagnostics` prints version, config path, engine, `trans`/`gawk`/`git` presence, the embedded language count and whether it matches the installed `trans -list-all` (count only), terminal capabilities, clipboard backend, and watch-root status — never file contents.
- **Packaging:** release tarball with binary, `README.md`, and `LICENSE`; `cargo install` for developers; distro packages deferred.
- **Versioning:** SemVer from `0.1.0`; version from `Cargo.toml`; releases only on annotated `v*` tags; no self-updater.
- **Config compatibility:** `version = 1`; unknown keys warn, never fail; read once at startup, no hot reload.

## 8. Acceptance criteria

- [ ] AC-1: Launching Robin in a git repository renders the seven home panes with the keys `[1] [2] [3] [4] [5]`, an unkeyed system monitor, and an unkeyed shortcut guide, matching the Figma home frame's structure plus the revision-3 guide.
- [ ] AC-2: Creating a file of any extension under the watched folder makes it appear in `[2]` within 300 ms without user action.
- [ ] AC-3: Editing a watched file moves it to the top of `[2]` within 300 ms.
- [ ] AC-4: Pressing `[A]` in `[2]` and entering a new path re-points the watcher; the list reflects only the new folder.
- [ ] AC-5: Opening a modified text file shows added lines with a green background and `+` and removed lines with a red background and `-`; `ESC` returns to home.
- [ ] AC-6: `[4]` shows the same branch name as `git rev-parse --abbrev-ref HEAD` and the same entries as `git status --short` at launch.
- [ ] AC-7: `[5]` shows the same first 50 lines as `git log --oneline -n 50` at launch.
- [ ] AC-8: The system monitor shows non-zero CPU and RAM figures that change between two refreshes 2 s apart.
- [ ] AC-9: `[A] Translator` opens the modal; text pasted with `[Alt+V] Paste here` appears in `Original`; `[Alt+Y] Copy all` places the result on the OS clipboard (verified by pasting into another program); a plain `V` or `Y` types that letter instead.
- [ ] AC-10: With the network disabled, the translator shows a visible failure state within 10 s and the app remains responsive.
- [ ] AC-11: At 80×24 the app renders without panic and without overlapping panes.
- [ ] AC-12: Running the app against a repository, then inspecting `git status`, shows no modification made by Robin.
- [ ] AC-13: Every interactive element is reachable with the keyboard alone; no mouse is required.
- [ ] AC-14: The translator modal displays the engine in use; setting a different engine in configuration changes what the modal reports, verified against a stub `trans` on `PATH`.
- [ ] AC-15: After a translation, no file under the config, state, or cache directories contains the translated text.
- [ ] AC-16: Changing the source and target selectors changes the `-s` and `-t` arguments Robin passes to `trans`, verified against a stub `trans` that records its argv.
- [ ] AC-17: Selecting a binary file in `[2]` and opening it shows a "not text" state; the app does not render mojibake or panic.
- [ ] AC-18: A file whose name contains `ESC ]0;x BEL` is displayed literally in `[1]` and `[2]`; the terminal title does not change, verified by an assertion on the rendered buffer.
- [ ] AC-19: Opening a 3 MiB file shows the "too large" state; resident memory stays within the 150 MB budget.
- [ ] AC-20: With `trans` removed from `PATH`, the translator modal shows the "missing dependency" state naming `translate-shell`, and every other pane keeps working.
- [ ] AC-21: `Ctrl-C` exits with status **130** and leaves the terminal with echo enabled and the cursor visible; `q` exits with **0**.
- [ ] AC-22: `robin --diagnostics` exits 0, prints the version and the detected `trans` state, and prints no file contents.
- [ ] AC-23: Pressing `Alt+S` or `Alt+T` opens the language list at any time, including with text in the input; `ESC` closes it without changing the value; selecting an entry updates that selector's header and the next invocation's argv.
- [ ] AC-24: The embedded language table is set-equal to the committed `trans -list-all` fixture: 159 codes, and each entry's display name matches the fixture's English name.
- [ ] AC-25: With "Portuguese (Brazilian)" selected as target, a translation passes `-t pt-BR` to `trans`, verified against a stub that records argv.
- [ ] AC-26: Every invocation recorded by the stub contains `-b`, and `Result` shows only the translated text — no source line, no pronunciation, no alternatives block.
- [ ] AC-27: Typing `braz` in the language list narrows it to `Portuguese (Brazilian)`; `ESC` closes the list and leaves the previous value unchanged.
- [ ] AC-28: A config containing an unknown code (`target_language = "xx"`) starts Robin with a visible warning, falls back to `pt-BR`, and never fails to launch.
- [ ] AC-29: At 120×40 the language list's height is the smaller of (modal height − 4 rows) and the space below the modal's header row; the modal's `Result` and `Target:` labels stay visible while the list is open; at 80×24 the list stays inside the modal with neither its own header nor its scrollbar clipped.
- [ ] AC-30: With 159 entries and no filter, the scrollbar thumb is visible and proportional to visible/total; `End` scrolls to `Zulu` and the thumb reaches the bottom; filtering to 3 entries hides the scrollbar.
- [ ] AC-31: With `--watch` pointing at a different git repository, selecting a modified file in `[2]` and pressing `d` shows that file's working-tree diff, not the "outside the repository" state; a file outside every repository still shows that state.
- [ ] AC-32: At 120×40 and 80×24 the translator footer shows `Enter` translate, `ESC` close, `Alt+V` paste, `Alt+Y` copy, `Alt+S` source, `Alt+T` target, `Ctrl+U` clear, and `Ctrl+C` quit; no hint is clipped.
- [ ] AC-33: In the translator, `Ctrl+C` exits with status 130; `Alt+C` copies nothing; `Alt+Y` and `Ctrl+Y` copy the result to the clipboard; a plain `y` inserts the letter (D84).
- [ ] AC-34: With an empty translator input, two frames 500 ms apart differ in the cursor cell at the placeholder; with text, the cursor is at the end of the last line; with the language list open, no cursor cell is drawn.
- [ ] AC-35: The translator, language list, folder prompt, and diff overlay each paint their whole interior with `Rgb(35, 43, 54)`; diff `+` and `-` cells keep their glyphs and use backgrounds distinct from the surface.
- [ ] AC-36: Creating a file under the repository root makes it appear in `[1]` within 1 s without a restart; deleting it removes the row; a collapsed folder stays collapsed and the selected path stays selected.
- [ ] AC-37: Committing in another terminal updates `[4]` and `[5]` within 2 s without any event under the watched root and without user action.
- [ ] AC-38: With a 50 000-file fixture, no second tree walk starts while one is running; a forced listing failure leaves the previous rows visible and reports the cause.
- [ ] AC-39: Modifying a watched file shows `● M` until the row is selected or opened; creating one shows `● N`; selecting the row clears its marker.
- [ ] AC-40: A watched file whose relative path exceeds three rendered lines is shown in exactly three lines, the third ending in `…`; selecting it still opens its diff and the diff title carries the full path.
- [ ] AC-41: `[A]` with `../sibling` and with `subdir` re-points the watcher relative to the repository root; `~/logs` re-points to the home logs folder; `watch_root = "subdir"` in config starts with that folder; `--watch subdir` does the same.
- [ ] AC-42: The shortcut guide sits below Git log with the same height as Tools and the system monitor; at 120×40 it uses two columns, at 80×24 one; every entry it shows for the focused pane is bound and works.
- [ ] AC-43: Opening the diff, the translator, or the language list changes the shortcut guide to that surface's keys; closing it restores the focused home pane's keys.
- [ ] AC-44: The README key map matches the implemented keys, including `[Alt+Y] Copy all`, `[Enter] Translate`, `Alt+S`/`Alt+T`, and `Ctrl+C` quit.
- [ ] AC-45: The translator's two panels are titled `Original` and `Result` with no digit prefix, and the language rows read `Source: …` and `Target: …` with no key hint; the numbers appear only on the five home panes.
- [ ] AC-46: With an empty input, pressing `S`, `T`, `V`, or `Y` inserts that letter and neither opens a list nor touches the clipboard; `Alt+S`, `Alt+T`, `Alt+V`, and `Alt+Y` perform those actions at any time and with any input.

## 9. Constraints

- **Repository rules (inherited, non-negotiable):** AGPL-3.0-or-later; written tests required; CI gate; `docs/design/DESIGN.md` for SOLID deviations; `docs/spec` as the source of truth for scope.
- **Platform:** Linux only, first-class (X11 and Wayland); correct in tmux.
- **Distribution:** one self-contained binary **plus** the external `translate-shell` and its `gawk` requirement, detected at startup.
- **Performance:** cold start ≤ 150 ms; watch latency ≤ 300 ms; idle CPU ≤ 2%; RSS ≤ 150 MB; correct on 50 000-file repositories.
- **Liveness:** tree ≤ 1 s after an event (≤ 5 s by poll); git status/log ≤ 2 s; at most one refresh of each kind in flight; overlays never pause it.
- **Modal palette:** `Rgb(35, 43, 54)` surface, `Rgb(220, 227, 236)` foreground, `Rgb(76, 90, 110)` border. Changing the palette is a spec change, not a styling tweak.
- **Documentation:** the README key map changes in the same commit as any key change; `docs/spec` stays in English.
- **Team:** one developer with AI agents; written ACs and golden-file tests carry the specification.
- **Ownership:** the user owns the repository; Robin writes nothing into it.
- **No backend operated by Robin:** translation is delegated to the local `translate-shell` CLI, which calls a public engine; Robin stores no keys and runs no service.
- **Deadline:** none. The acceptance criteria in §8 are the schedule.
- **Design:** Figma file `5GWJWOfktSgpkHQHehPTuf` is a visual guide; this document is the authority. Where the two disagree, the spec wins and the design is corrected afterwards (D70).
- **Stack:** Rust (current stable, edition 2024) + Ratatui 0.30.2 + crossterm 0.29.0; workspace of four crates: `core` (domain + ports, no I/O), `adapters`, `tui`, `robin` (composition).
- **Concurrency:** threads with one `mpsc` channel into the UI loop; no async runtime.
- **Build target:** `x86_64-unknown-linux-gnu` (glibc); musl static deferred.
- **Language table:** generated from a committed `trans -list-all` fixture by a checked-in generator; regenerating is a reviewable diff, and CI asserts the checked-in table equals the fixture (AC-24). No language data is typed by hand.

## 10. Decisions

| # | Decision | Rationale |
| --- | --- | --- |
| D1 | Depth: MVP, 7 rounds (0–5, 7) | Single-user tool, but with filesystem watching, git, system metrics, and an external CLI |
| D2 | Product: terminal workbench over a repository, with a translator and a diff viewer | The design's panes are file-centric; translation is one tool, not the whole product |
| D3 | Primary user: developer inside the repository on Linux | The design is keyboard-first and terminal-native |
| D4 | Core loop: watched folder → changed file → open → diff/translate → copy | The smallest loop that uses every pane |
| D5 | `[2]` lists **all files** under a watched folder; `[A]` re-points the root | User correction: `.lang` was a placeholder; Robin processes every file in the selected folder |
| D6 | Git panes are read-only display; no drill-down, no actions | The product must not become a git client |
| D7 | MVP pane set as in §5; `[B]`–`[E]` are placeholders | Smallest slice that still matches the home frame |
| D8 | Structure and key hints follow the design where it specifies them; the spec wins on any conflict (D70). Colors and type follow the terminal theme | A TUI cannot render the design's wallpaper; only the terminal can be translucent |
| D9 | Git log pane is `[5]`, not `[6]` | Numbering error in the design, corrected in Figma on 2026-11-30 (7 labels, 7 frames) |
| D10 | No app-rendered wallpaper or image background | Only Kitty/sixel terminals show in-grid images; not a v1 requirement |
| D11 | Translation is delegated to the local `translate-shell` (`trans`) CLI | User choice: free, no account, no key |
| D12 | All **159** languages of `trans -list-all` (Appendix A), chosen through **two selectors** — `Alt+S` source, `Alt+T` target — each opening a language list, displayed by English name with the code as the value, defaulting to `en` and `pt-BR` | User correction: explicit source and destination selection; the selector modal is in the design (frame `4:6`); scope expanded on 2026-12-02 to the full list |
| D13 | Network is required for translation only | Files, git, and metrics are local |
| D14 | No deadline; acceptance criteria are the schedule | User: "No limit date" |
| D15 | Success = no pane role is added, removed, renamed, or re-scoped after 3 weeks of daily use | User confirmed the reading of "the roles will be fully revamped" |
| D16 | Linux only in v1; macOS buildable but untested | Clipboard and path work double for users who do not exist |
| D17 | Layout correct at ≥ 120×40, usable at 80×24, tmux supported | Six panes below 80×24 cannot stay honest |
| D18 | Performance budgets: 150 ms start, 300 ms watch, 2% idle CPU, 150 MB RSS, 50k files | Makes "feels like a command" testable |
| D19 | Require `translate-shell` + `gawk` on `PATH`; detect and report at startup | Respects the chosen tool; vendoring would not remove the `gawk` dependency |
| D20 | Rust + Ratatui 0.30.2 + crossterm 0.29.0 | Exact rendering assertions and 150 ms startup are the deciding criteria; Go is the fallback option |
| D21 | Pin exact crate versions; upgrade deliberately with golden files re-baselined in the same commit | Ratatui is pre-1.0 and breaks on minor bumps |
| D22 | Threads + `mpsc`, no async runtime | Four blocking sources do not justify a reactor; keeps `core` testable without I/O |
| D23 | Git via subprocess with fixed argv and a 2 s timeout | The panes display output (D6); linking a git library would rebuild the excluded git client |
| D24 | `notify` 9 + `notify-debouncer-full`, recursive, 200 ms debounce, all files except `.git` | Meets the 300 ms budget; no extension filter, per D5 |
| D25 | `sysinfo` for CPU/RAM; `nvml-wrapper` for GPU, `n/a` when absent | No cross-vendor GPU data exists without vendor SDKs; a dash beats a lie |
| D26 | `arboard` for clipboard | Only option with first-class Wayland; AC-9 depends on it |
| D27 | TOML at `$XDG_CONFIG_HOME/robin/config.toml`; CLI > env > file > default | Readable, diffable, native to Linux users |
| D28 | Four-crate workspace with `core` free of I/O | The repo's DIP rule becomes compiler-enforced |
| D29 | `insta` snapshots on Ratatui `TestBackend`; stub `trans`; temp git repos; no network in CI | Makes AC-5, AC-10, AC-11, AC-14, AC-16 verifiable |
| D30 | Ship glibc; defer musl static | `arboard`'s Linux backend needs X11/Wayland client libraries; static musl is unverified |
| D31 | No file parsing in v1: files are bytes, diffed as text | `.lang` was a placeholder; a parser with no consumer is an abstraction without a boundary |
| D32 | Diff comes from `git diff --no-color --no-ext-diff -- <path>`, rendered by Robin | The diff the user sees must be the diff they will commit |
| D33 | Key `A` is pane-scoped, not global | The design attaches `[A]` labels to their pane, resolving the collision by placement |
| D34 | `trans` is invoked with argv only (no shell), text on stdin, 10 s timeout | Removes quoting and injection; one result line matches the `Result` panel |
| D35 | Paste replaces the input; copy copies the result only | A translation input is one unit of text |
| D36 | No session persistence: config only | Fewer files that could hold translated content; AC-15 stays trivial |
| D37 | Tree respects `.gitignore`, hides `.git`, does not follow symlinks, lazy-loads | Matches developer expectations and keeps 50k-file repos responsive |
| D38 | The watched folder may be any absolute path; `.gitignore` filtering applies only inside the repo | Design places no restriction; files often live outside the code repo |
| D39 | Unit on `core`; integration per adapter; headless TUI tests, no separate E2E harness | The four adapters are the touchpoints the repo rules target |
| D40 | Explicit buffer assertions for colour/layout; one full-frame home snapshot | Repo prefers explicit assertions; snapshot edits need approval, so keep them few |
| D41 | CI: locked build → fmt → clippy `-D warnings` → test + llvm-cov gate → release build → `cargo deny` | The repo's mandated order, plus licence/advisory checks for an AGPL-distributed binary |
| D42 | Property tests over the diff parser instead of a fuzz target in v1 | Deterministic, CI-friendly, covers "malformed hunk must not panic" |
| D43 | One audited sanitisation function strips C0/C1 controls (except `\n`, `\t`) from all external text | Terminal escape injection is the RCE of TUI applications |
| D44 | 2 MiB / 20 000-line diff cap, 1 MiB git cap, NUL-byte binary detection, explicit "too large"/"not text" states | Silent truncation causes wrong reviews |
| D45 | No secret handling in v1 | `trans` needs no key; secret management without a secret is pure risk |
| D46 | Seven first-class error states with cause and next action | All are reachable in the first week of real use |
| D47 | No colour-only meaning; glyph + text markers; visible focus; screen readers out of scope | A TUI cannot fix terminal accessibility but must not add colour-only semantics |
| D48 | `scripts/budget.sh` with `hyperfine` on a 50k-file fixture; CI ceiling 400 ms / 600 ms, spec targets verified locally per release | Noisy CI runners would otherwise force the gate to be weakened |
| D49 | Logs at `$XDG_STATE_HOME/robin/robin.log`, 1 MiB × 3, `warn` by default, never content | Enough for a bug report, nothing that breaks R17 |
| D50 | Exit codes: `q`=0, Ctrl-C=130, panic=101, startup error=1, usage=2; terminal restored on every path | Scripts need honest statuses; a wedged terminal is the worst TUI failure |
| D51 | No telemetry, no crash upload, no version check | The only network call should be the one the user asked for |
| D52 | `--diagnostics` prints environment facts, never content | Removes most questions a bug report would need |
| D53 | Release tarball + `cargo install`; no distro packages in v1 | One reproducible artifact, no premature packaging promises |
| D54 | SemVer `0.1.0`, tags `v*`, immutable artifacts, version from `Cargo.toml` | Inherited release rules; auditable history |
| D55 | Config `version = 1`, unknown keys warn, no hot reload | Cheap forward compatibility without a state machine |
| D56 | Modal keys are `[V]` paste and `[C]` copy; `[A]` is never bound twice on one screen. The copy key is superseded by D72 (`[Y]`), and every action is a chord since D84 | The design bound `[A]` to both paste and copy; only one was reachable; `[C]` implied `Ctrl+C` |
| D57 | The `[2]` pane is named **Watched files** | It lists all files, not test files; the old label contradicted D5 |
| D58 | The language list overlay is part of the MVP modal (design frame `4:6`) | User supplied the selector frame; the behaviour now has a visual reference |
| D59 | The 159-language table is generated into the binary from a committed `trans -list-all` fixture; Robin never calls `trans -list-all` at runtime | A `bash`+`gawk` subprocess costs ~150–400 ms, which would consume the whole startup budget; the tool is frozen, so drift risk is low |
| D60 | Every language displays as `<English name> (<code>)` — e.g. `Portuguese (Brazilian) (pt-BR)` — and the code is the value passed to `trans` | The user asked for a human-readable key over the tool's value; keeping the code visible makes a bug report unambiguous |
| D61 | Native names are indexed for search but never rendered | Arabic, Hebrew, Urdu, Pashto, Persian, Sindhi, Uyghur and Yiddish reorder inside a cell grid; a scrambled row is worse than an English name |
| D62 | The selected pair is session-only; the config file supplies the defaults | Robin writes nothing implicitly, and rewriting TOML would destroy the user's comments |
| D63 | An unknown language code in config warns and falls back to the default | A typo in one key must not stop Robin from launching |
| D64 | `trans` is always invoked with `-b`; a stub test asserts it | Verbose output breaks the one-block `Result` panel and the 10 s timeout budget |
| D65 | The overlay scrolls, opens scrolled to the current value, and keeps the selection visible | 159 entries do not fit in any terminal; opening at the top would hide the current choice |
| D66 | Incremental, case- and diacritic-insensitive filter over code, English name, and native name | Typing three letters beats scrolling 159 rows |
| D67 | Codes are offered exactly as `trans -list-all` reports them (`pt-BR`, `pt-PT`, `zh-CN`, `zh-TW`); short aliases such as `pt` are accepted in config only | One list, one value per language; the UI must not invent a code the tool never reported |
| D68 | The language list's height is derived from the modal — `max_height = modal_height − 4 rows` (64 design-px at a 16-px cell pitch), floor 5 rows — anchored below the modal's header row so the panel labels stay visible, and never taken from the design's 432-px box | A fixed box wastes screen at 120×40 and clips at 80×24; anchoring below the header row is what keeps `Result` and `Target:` readable while the list is open |
| D69 | The language list always draws a vertical scrollbar when the filtered set exceeds the visible rows, never when it fits | 159 entries against ~16 rows is the normal case; without a scrollbar the list looks complete and hides 140 entries |
| D70 | Figma is a design guide, not a contract: where the design disagrees with this spec, the spec wins and the design is updated afterwards | User instruction, 2026-12-02 — code decisions take precedence over illustrative mock content |
| D71 | A diff is resolved against the repository that contains the selected file, not the session repository | The watched folder may be a different repository (D38); only the file's own repository has its diff |
| D72 | Copy is `[Alt+Y]` (and `Alt+Y`/`Ctrl+Y` at any time); plain `y` types text since D84; `Alt+C` is removed; `Ctrl+C` remains the global quit (130) and is labelled as quit | `[C]` implied `Ctrl+C`, which exits; `Y` is the mnemonic for yank and matches the existing `Ctrl+Y` alias |
| D73 | The translator shows a permanent two-row footer with its complete key set | Discoverability must not depend on a modifier or a hidden help screen; two rows fit at 80×24 and leave the panels usable |
| D74 | A software block cursor blinks at 500 ms: placeholder when empty, end of text when not, hidden while the language list is open | The terminal cursor is hidden globally; a software marker signals immediate typing without changing terminal state on every modal |
| D75 | Every overlapping surface uses one opaque palette: `Rgb(35, 43, 54)` background, `Rgb(220, 227, 236)` foreground, `Rgb(76, 90, 110)` border; diff `+`/`-` tints are adjusted for contrast | A single surface separates overlays from the home screen and prevents per-modal palette drift; the diff keeps its glyph semantics |
| D76 | Balanced liveness: tree on watch events under the repository root plus a 5 s poll; git status/log on events plus a 2 s poll; coalesced so no two runs overlap; a failure keeps the last good data | The user must not restart to see changes; a 50k-file walk is too expensive for a 1 s cadence, while a 2 s git subprocess is affordable |
| D77 | Refreshes continue while an overlay is open | Closing a modal should reveal current data, and coalescing already bounds the cost |
| D78 | A tree refresh preserves collapsed directories, the selection by path (or the nearest surviving row), and the scroll offset | A refresh that moves the user's place is worse than a stale pane |
| D79 | A watched row carries `● M` (yellow) for a modification or `● N` (green) for a creation, persisting until the row is selected or opened; the `HH:MM` column from Round 3 Q5 is dropped | The marker is the information the user asked for; the time column costs the width the 3-line wrap needs |
| D80 | `[2]` shows the path relative to the watched root, wrapped to at most 3 lines, cursor on the first line, continuations aligned, `…` on the third line when it still does not fit; the full path stays available in the diff title | The absolute prefix wastes the width; a bounded wrap keeps every row selectable and the complete name reachable |
| D81 | Relative watched paths resolve against the repository root (the start directory outside a repo), with `~` expanded, in `--watch`, `watch_root`, and `[A]`; config accepts relative paths | One anchor, matching Round 3 Q5; the repository root is the stable project reference the user sees |
| D82 | A contextual shortcut pane sits in the third column below Git log, at the height of Tools and the system monitor, using two compact columns at 120×40 and one at 80×24 | Discoverability must not require a new key or a new surface; the fixed height preserves the home layout |
| D83 | The shortcut pane follows the active surface: the focused home pane normally, and the diff, translator, or language list while one owns the keyboard | A guide that describes a pane the keyboard is not talking to is worse than no guide |
| D84 | Every translator action is a chord — `Alt+S` source, `Alt+T` target, `Alt+V` paste, `Alt+Y` copy (plus `Ctrl+Y`); plain letters always type, with no empty-input special case | The modal is a text field: a sentence can start with `S`, `T`, `V`, or `Y`, and the first keystroke opened a list instead of typing (supersedes the D56/D72 empty-input rule) |
| D85 | The translator panels are titled `Original` and `Result`, without the `[1]`/`[2]` prefixes, and the language rows carry no key hint | The numbers are the home-pane navigation keys; on a two-panel modal they imply a switch that does not exist, and the permanent footer already lists the keys |

## 11. Risks

| Risk | Impact | Mitigation |
| --- | --- | --- |
| Watching *all* files picks up build output, sockets, and huge trees | `[2]` becomes noise; inotify limits exhausted | Ignore `.git` and `.gitignore` matches; debounce; surface watch-limit errors visibly |
| Very large or binary files selected for diff | Memory spike or mojibake | Size cap and explicit "not text" state (AC-17) |
| Translation provider terms/cost change | Translator stops being usable | Provider-agnostic adapter; engine override |
| Terminal capability variance (Wayland clipboard, truecolor) | Core actions silently fail | Capability probe at startup + explicit failure state; test on Kitty and GNOME Terminal |
| Scope creep toward editor/git client | v1 never ships | §4 non-goals; any addition requires a spec change |
| Figma and spec drift | Implementers follow the wrong source | Figma = layout; SPEC = behavior; divergences logged in Kickoff.md |
| `translate-shell` is effectively frozen: last release v0.9.7.1 (2023-02), last commit 2024-12, 117 open issues | No upstream fixes when an engine endpoint changes | Wrap in a `Translator` interface; engine override + fallback (`google` → `bing`); surface the error verbatim |
| Google engine intermittently returns "rate limiting" (open issue #552, 2026-08, unresolved in 2026-11) | Translation fails with no visible cause | Detect the stderr signature, retry once with another engine, then show a state with a retry action |
| `trans` sets a 2 s internal `READ_TIMEOUT` in its script | Calls abort on slow networks | Bounded outer timeout (10 s); treat the internal one as a failure mode |
| Ratatui is pre-1.0 (0.30.2) | Minor upgrades break the view layer | Exact pinning; upgrade + re-baseline golden files in one commit |
| GPU metrics are NVIDIA-only | The monitor shows `n/a` on AMD/Intel | Explicit `n/a` state; document the limitation |
| Clipboard fails on some Wayland compositors (no data-control protocol) | Copy/paste silently does nothing | `arboard` error surfaces as an in-modal message with the reason |
| Terminal escape injection via file names, git output, or `trans` output | Arbitrary terminal manipulation, up to clipboard writes | Single sanitisation gate (D43) + AC-18 |
| A 500 MB file opened by accident | Memory spike, frozen UI | Size caps before reading (D44) + AC-19 |
| Panic or hard kill leaves the terminal in raw mode | User's shell becomes unusable | Panic hook + signal handlers restoring state (D50, AC-21) |
| `trans -list-all` is column-aligned and has no machine-readable format | The generator misparses after an upstream change | Generator splits on runs of 2+ spaces and asserts exactly 159 entries with 3 fields; fails loudly rather than silently dropping languages |
| The embedded 159-entry table goes stale if `trans` ever adds a language | The selector silently misses a language | `--diagnostics` compares the embedded count with the installed `trans -list-all`; regeneration is one script run against a committed fixture |
| Language codes embed region/script subtags (`pt-BR`, `zh-TW`, `sr-Cyrl`, `mn-Mong`) | A hand-written normaliser strips them and translates the wrong variant | Codes are passed through verbatim (D67); no case folding, no splitting, no aliasing in the adapter |
| The modal is only ~20 rows at 80×24, so `modal − 4` leaves a short list | Header or scrollbar clipped on small terminals, or the list taking the whole modal | Floor of 5 rows plus a full-modal fallback below 9 rows; AC-29 asserts both sizes |
| The design shows a fixed 432-px list box | An implementer copies the pixel height and breaks at other sizes | D68 + D70: the design is a guide and the sizing rule lives in this document |
| Polling a 50 000-file tree can consume CPU and delay frames | Idle CPU budget exceeded; sluggish UI | Event-driven refresh first; 5 s tree poll; coalesce; one walk in flight; extend `scripts/budget.sh` to cover refresh |
| A background refresh can move the user's selection or scroll | The user loses their place while reading | Preserve collapsed set, selection by path, and offset; test insert/remove above the cursor (D78) |
| The fixed modal palette can clash with a light terminal theme | An unreadable modal | Explicit foreground/background pair; contrast checked at 80×24; a theme-derived tint is deferred |
| The blinking cursor can distract or waste CPU | Idle CPU budget exceeded | Driven by the existing 250 ms tick; no extra thread; 500 ms period |
| The shortcut guide can drift from the real key map | The guide lies and the user learns wrong keys | One key-map table used by both the handler and the renderer; AC-42 asserts the guide against it |
| Changing the copy key is a breaking key-map change | A user presses `C` and loses the result | `Ctrl+C` is labelled quit everywhere; release note; README updated in the same change |
| Chord hints widen every translator label | A hint or a language name clips at 80×24 | The footer is measured at both sizes in tests; the language rows carry no hint, only the footer does |
| Wrapping rows to 3 lines complicates scroll math | Selection or offset off by one; rows clipped | Offset in rendered lines; tests for 1-, 2-, and 3-line rows at 80×24 |
| Resolving CLI paths against the repository root can surprise shell users | The wrong folder is watched | Documented; `--diagnostics` prints the resolved absolute path; the status line echoes it after a change |

## 12. Open questions and pending confirmations

- [x] O1: ~~Meaning of the success metric~~ — resolved: D15.
- [x] O2: ~~Which `.lang` format must be parsed~~ — resolved: none; `.lang` was a placeholder, see D31.
- [x] O3: ~~Which translation provider~~ — resolved: `translate-shell`, see D11.
- [x] O4: ~~Does "all files" include a folder outside the repo?~~ — resolved: any absolute path, see D38.

*No open questions remain from revision 1.*

**Resolved in revision 2** (Round 9, 2026-12-02)

- [x] O5: ~~Embedded table versus runtime `trans -list-all`~~ — **embedded** (D59).
- [x] O6: ~~Endonyms rendered?~~ — **search-only, never rendered** (D61).
- [x] O7: ~~Selection persisted to config?~~ — **session-only** (D62).
- [x] O8: ~~Figma headers show `en` / `pt-BR`, overlay is a `LIST HERE` placeholder~~ — **dismissed.** The design is a guide (D70); the overlay is sized from the modal (D68) and the design gets updated later.
- [x] O9: ~~`[2]` mock rows show `Test1.lang`~~ — **dismissed.** Illustrative sample names carry no requirement (D70).

*No open questions; revision 2 is approved.*

**Revision 3** (Round 12, 2026-12-07)

- [x] O10: ~~Which key replaces `C` for copy?~~ — **`Y`** (D72).
- [x] O11: ~~How complete are the translator hints?~~ — **two-row footer with the full set** (D73).
- [x] O12: ~~Cursor: software or hardware?~~ — **software, 500 ms** (D74).
- [x] O13: ~~Modal background scope?~~ — **all overlapping surfaces, one palette** (D75).
- [x] O14: ~~Refresh cadence?~~ — **events + 2 s/5 s, coalesced** (D76, D77).
- [x] O15: ~~Does a refresh preserve tree state?~~ — **yes** (D78).
- [x] O16: ~~Marker semantics?~~ — **persistent until seen** (D79).
- [x] O17: ~~Watched row format?~~ — **relative, ≤ 3 lines, ellipsis** (D80).
- [x] O18: ~~Relative path base?~~ — **repository root, `~` expansion** (D81).
- [x] O19: ~~Shortcut guide layout and context?~~ — **two columns, active surface** (D82, D83).

*No open questions; revision 3 is approved (2026-12-07).*

**Revision 4** (2026-12-08)

- [x] O20: ~~Do `S`, `T`, `V`, and `Y` stay plain keys while the input is empty?~~ — **no; all four are chords** (D84).
- [x] O21: ~~Do the translator headers keep their pane numbers?~~ — **no; `Original` and `Result`, no prefix** (D85).

*No open questions; revision 4 is approved (2026-12-08).*

## 13. Change log

| Date | Change | Reason |
| --- | --- | --- |
| 2026-11-30 | Initial draft from Round 0 | Kickoff started |
| 2026-11-30 | Git log renumbered `[6]` → `[5]`; git panes defined as read-only display | User correction; design file fixed to match |
| 2026-12-01 | Translator = `translate-shell`; all languages, initial `en ↔ pt-BR`; network for translator only; no deadline; dependency and rate-limit risks added | User answers to Round 1 (Q4, Q6, Q8, Q11) |
| 2026-12-01 | Stack fixed: Rust + Ratatui, four-crate workspace, threads, subprocess git, glibc target; D20–D30 | Round 2 accepted in full |
| 2026-12-01 | `.lang` dropped: `[2]` lists **all files**; translator gains two language selectors; product reframed as file-centric | User corrections to Round 3 (Q1, Q8) |
| 2026-12-01 | Quality and security fixed: sanitisation gate, size caps, error-state inventory, CI jobs, coverage, budget script; D38–D48 | Round 4 accepted in full |
| 2026-12-01 | Operations fixed: exit codes, terminal restore, logging, diagnostics, no telemetry, packaging, versioning, config compatibility; D49–D55, AC-21, AC-22 | Round 5 accepted in full (Round 6 folded in) |
| 2026-12-01 | **Approved.** Language selector modal adopted from design frame `4:6`: `[S]`/`[T]` selectors, `[V]`/`[C]` modal keys, `[2]` renamed "Watched files"; D56–D58, AC-23 | Round 7 confirmation |
| 2026-12-02 | **Revision 2 (pending approval).** Scope expanded to the full 159-language set with display-name → code mapping; `-b` made a tested invariant; D59–D67, R23–R24, AC-24–AC-28, Appendix A | User supplied `trans -list-all` output and required friendly names plus `-b` |
| 2026-12-02 | **Revision 2 approved.** Language list sized from the modal (`− 4 rows`) with a mandatory scrollbar; Figma demoted to a guide that follows code decisions; R25–R26, AC-29–AC-30, D68–D70 | User: disregard the design's `pt`/`pt-BR`, missing scrollbar, and fixed height; the list must scroll and be 64 px shorter than its container |
| 2026-12-03 | **Fix.** A `[2]` diff is resolved against the repository that contains the file; watching another repository no longer reports "outside the repository"; D71, AC-31 | Live bug report: `--watch /home/george/Projects/Current/T` showed no diff for `fodase.txt` although `git diff` had output |
| 2026-12-07 | **Revision 3 approved.** Translator key footer and blinking cursor; `[Y]` replaces `[C]` for copy; one bluish-gray surface for all overlays; live tree/git refresh with preserved state; persistent watched-change markers; relative paths wrapped to 3 lines; relative watched paths; contextual shortcut guide; R27–R37, AC-32–AC-44, D72–D83 | User report: copy looked like `Ctrl+C`, hints were undiscoverable, only `[2]` was live, long names were cut, relative paths and a change marker were missing |
| 2026-12-08 | **Revision 4 approved.** Translator panels renamed `Original`/`Result` (no `[1]`/`[2]`); `S`/`T`/`V`/`Y` become `Alt+S`/`Alt+T`/`Alt+V`/`Alt+Y` and plain letters always type; AC-45, AC-46, D84, D85 | User report: the numbers implied a panel switch that does not exist, and a sentence starting with S or T opened the language list instead of typing |

## Appendix A — Supported languages (159)

Source: `trans -list-all` (translate-shell v0.9.7.1) on the user's machine, 2026-12-02. The **code** column is the value passed to `trans` verbatim; the **display name** column is the English name the selector shows, followed by the code in parentheses. Order is the tool's own order; the selector renders alphabetically by display name.

Formatting: `Portuguese (Brazilian) (pt-BR)`.

| Code | Display name |
| --- | --- |
| `af` | Afrikaans |
| `sq` | Albanian |
| `am` | Amharic |
| `ar` | Arabic |
| `hy` | Armenian |
| `as` | Assamese |
| `ay` | Aymara |
| `az` | Azerbaijani |
| `bm` | Bambara |
| `ba` | Bashkir |
| `eu` | Basque |
| `be` | Belarusian |
| `bn` | Bengali |
| `bho` | Bhojpuri |
| `bs` | Bosnian |
| `bg` | Bulgarian |
| `yue` | Cantonese |
| `ca` | Catalan |
| `ceb` | Cebuano |
| `ny` | Chichewa |
| `lzh` | Chinese (Literary) |
| `zh-CN` | Chinese (Simplified) |
| `zh-TW` | Chinese (Traditional) |
| `cv` | Chuvash |
| `co` | Corsican |
| `hr` | Croatian |
| `cs` | Czech |
| `da` | Danish |
| `prs` | Dari |
| `dv` | Dhivehi |
| `doi` | Dogri |
| `nl` | Dutch |
| `mhr` | Eastern Mari |
| `en` | English |
| `eo` | Esperanto |
| `et` | Estonian |
| `ee` | Ewe |
| `fo` | Faroese |
| `fj` | Fijian |
| `tl` | Filipino |
| `fi` | Finnish |
| `fr` | French |
| `fr-CA` | French (Canadian) |
| `fy` | Frisian |
| `gl` | Galician |
| `ka` | Georgian |
| `de` | German |
| `el` | Greek |
| `gn` | Guarani |
| `gu` | Gujarati |
| `ht` | Haitian Creole |
| `ha` | Hausa |
| `haw` | Hawaiian |
| `he` | Hebrew |
| `mrj` | Hill Mari |
| `hi` | Hindi |
| `hmn` | Hmong |
| `hu` | Hungarian |
| `is` | Icelandic |
| `ig` | Igbo |
| `ilo` | Ilocano |
| `id` | Indonesian |
| `ikt` | Inuinnaqtun |
| `iu` | Inuktitut |
| `iu-Latn` | Inuktitut (Latin) |
| `ga` | Irish |
| `it` | Italian |
| `ja` | Japanese |
| `jv` | Javanese |
| `kn` | Kannada |
| `kk` | Kazakh |
| `km` | Khmer |
| `rw` | Kinyarwanda |
| `tlh-Latn` | Klingon |
| `gom` | Konkani |
| `ko` | Korean |
| `kri` | Krio |
| `ckb` | Kurdish (Central) |
| `ku` | Kurdish (Northern) |
| `ky` | Kyrgyz |
| `lo` | Lao |
| `la` | Latin |
| `lv` | Latvian |
| `ln` | Lingala |
| `lt` | Lithuanian |
| `lg` | Luganda |
| `lb` | Luxembourgish |
| `mk` | Macedonian |
| `mai` | Maithili |
| `mg` | Malagasy |
| `ms` | Malay |
| `ml` | Malayalam |
| `mt` | Maltese |
| `mi` | Maori |
| `mr` | Marathi |
| `mni-Mtei` | Meiteilon |
| `lus` | Mizo |
| `mn` | Mongolian |
| `mn-Mong` | Mongolian (Traditional) |
| `my` | Myanmar |
| `ne` | Nepali |
| `no` | Norwegian |
| `or` | Odia |
| `om` | Oromo |
| `pap` | Papiamento |
| `ps` | Pashto |
| `fa` | Persian |
| `pl` | Polish |
| `pt-BR` | Portuguese (Brazilian) |
| `pt-PT` | Portuguese (European) |
| `pa` | Punjabi |
| `qu` | Quechua |
| `otq` | Querétaro Otomi |
| `ro` | Romanian |
| `ru` | Russian |
| `sm` | Samoan |
| `sa` | Sanskrit |
| `gd` | Scots Gaelic |
| `nso` | Sepedi |
| `sr-Cyrl` | Serbian (Cyrillic) |
| `sr-Latn` | Serbian (Latin) |
| `st` | Sesotho |
| `sn` | Shona |
| `sd` | Sindhi |
| `si` | Sinhala |
| `sk` | Slovak |
| `sl` | Slovenian |
| `so` | Somali |
| `es` | Spanish |
| `su` | Sundanese |
| `sw` | Swahili |
| `sv` | Swedish |
| `ty` | Tahitian |
| `tg` | Tajik |
| `ta` | Tamil |
| `tt` | Tatar |
| `te` | Telugu |
| `th` | Thai |
| `bo` | Tibetan |
| `ti` | Tigrinya |
| `to` | Tongan |
| `ts` | Tsonga |
| `tr` | Turkish |
| `tk` | Turkmen |
| `tw` | Twi |
| `udm` | Udmurt |
| `uk` | Ukrainian |
| `hsb` | Upper Sorbian |
| `ur` | Urdu |
| `ug` | Uyghur |
| `uz` | Uzbek |
| `vi` | Vietnamese |
| `cy` | Welsh |
| `xh` | Xhosa |
| `sah` | Yakut |
| `yi` | Yiddish |
| `yo` | Yoruba |
| `yua` | Yucatec Maya |
| `zu` | Zulu |

**Native names.** `trans -list-all` also reports a third column (the endonym: `Português Brasileiro`, `日本語`, `العربية`). It is kept in the committed fixture and used only to match filter input (D61); it is never rendered. Appendix A is the display contract.
