# Run — Revision 3: liveness, discoverability, modal polish

**Date:** 2026-12-07
**Objective:** implement approved `docs/spec/SPEC.md` revision 3 — R27–R37, AC-32–AC-44, D72–D83.
**Scope:** `crates/core`, `crates/adapters`, `crates/tui`, `crates/robin`, `README.md`, `docs/runs/`.
**Non-goals:** commits, branches, pushes, Figma edits, `docs/human_guide` creation, locale hardening of `adapters/git` (pre-existing defect).

## Acceptance criteria

AC-32 translator footer at 120×40 and 80×24; AC-33 `Ctrl+C` exits 130, `Alt+C` copies nothing, `Alt+Y`/`Ctrl+Y`/plain `y` copy; AC-34 blinking cursor at 500 ms in placeholder/end-of-text/hidden with list; AC-35 one opaque palette on every overlay; AC-36 tree live within 1 s, state preserved; AC-37 git status/log within 2 s without events; AC-38 no overlapping tree walks, failure keeps rows and reports cause; AC-39 `● M`/`● N` until selected; AC-40 watched path relative, ≤ 3 lines with `…`, full path in diff title; AC-41 relative watch paths resolved against the repo root, `~` expanded, `watch_root` and `--watch` included; AC-42 shortcut guide under Git log at Tools height, 2 columns at 120×40 and 1 at 80×24, entries work; AC-43 guide follows the active surface; AC-44 README key map matches.

## Change-control record

- Contract changes D72 (copy key `C` → `Y`) and D81 (`watch_root`/`--watch` accept relative paths) were approved when the user approved revision 3.
- The user explicitly approved editing three existing tests that encode the old contract: the relative-root rejection test in `core::config` (registered in the approval as `should_reject_the_watch_root_when_it_is_relative`; the test itself was named `should_reject_the_root_when_the_path_is_relative`, now `should_store_the_root_when_the_path_is_relative`), the same test in `adapters::config` (`should_reject_the_watch_root_when_it_is_relative`, now `should_store_the_watch_root_when_it_is_relative`), and `tui::app::should_copy_the_result_when_the_chord_is_pressed` (`Alt+C` → `Alt+Y`). `Approved-by: George da Silva de Oliveira Júnior, 2026-12-07`. No other existing test may be edited.

## Baseline

- `LC_ALL=C cargo test --workspace --locked` → 223 passed, 0 failed.
- Without `LC_ALL=C` four `adapters::git` tests fail on localized git stderr (Portuguese locale). Pre-existing, environment-dependent; recorded as out of scope.

## Log

| Phase | What | Result |
| --- | --- | --- |
| Baseline | full workspace test run | 223 green under `LC_ALL=C` |
| Plan | design fixed: core resolution helper, tree reload/refresh with coalescing, repo watcher, watched markers + wrap, palette, footer, cursor, shortcut module | delegated to implementer |
| Cycle 1 | implementer session 1 | core resolution, adapters test, main/cli, tree reload | done, core 82 green | no |
| Cycle 1 | implementer session 1 | app.rs partial (hit step cap) | resumed by lead | yes |
| Cycle 1 | lead | app.rs state machine finished: refresh scheduling, markers, keys, cursor, prompt | tui 73 green | — |
| Cycle 1 | implementer session 2 | ui.rs palette/footer/cursor (hit step cap, non-compiling) | resumed by lead | — |
| Cycle 1 | lead | ui.rs finished: palette, footer, cursor, copy label, diff tints, prompt/overlay styling, 8 tests | tui 81 green | — |
| Cycle 1 | lead | shortcuts module, HomeLayout.shortcuts, guide renderer, watched wrap/markers | tui 91 green | — |
| Cycle 1 | lead | strengthened palette tests to whole-interior, added cursor-at-end, diff keys, guide, wrap, marker tests | tui 94 green | — |
| Cycle 1 | lead | README key map and behaviour (AC-44) | updated | — |
| Cycle 1 | lead | `scripts/check.sh` under `LC_ALL=C LANG=C` | build, clippy, fmt, 274 tests, release build green | — |

## Decisions taken during implementation

- The translator footer is drawn in the last two rows of the panel bodies so `translator_panels`, `panel_body`, and `language_overlay` stay byte-identical; their size test depends on them. Body text uses `body_without_footer`.
- The shortcut guide is drawn with the home panes, before any overlay. A full-screen modal covers it, so AC-43 is verified at the state level (`guide_surface`) rather than by pixels; the guide is visible again when the modal closes.
- Guide entries were shortened ("fold", "edges", "folder") so two 17–18 column halves fit the 120×40 third column without truncation.

## Final report

`done-with-risks` — every acceptance criterion has test evidence and the CI-equivalent gate is green; the two residual risks are the guide being covered by a modal (AC-43 verified at state level) and the overlay guides listing primary keys only.

### What changed

- `crates/core/src/config.rs`: `apply_watch_root` accepts relative paths (rejects only empty), `expand_home` and `resolve_watch_path` (trim, `~`/`~/` expansion, join to the base, no canonicalisation).
- `crates/adapters/src/config.rs`: approved relative-root test rewritten.
- `crates/robin/src/main.rs`, `cli.rs`: `resolve_watch`, `--watch` and `watch_root` resolved against the repository root, `USAGE` and doc comment.
- `crates/tui/src/tree.rs`: `TreeState::reload` preserving collapsed folders, selection, and offset.
- `crates/tui/src/app.rs`: tree/git refresh scheduling (`TREE_POLL` 5 s, `GIT_POLL` 2 s, `EVENT_DELAY` 250 ms, cursor 500 ms), in-flight flags, keep-last-good on failure, `ChangeMark` + `watched_changes`, `Message::RepoWatch`, `Action::StartRepoWatch`, copy on `Y`/`Alt+Y`/`Ctrl+Y`, software cursor, relative prompt resolution.
- `crates/tui/src/run.rs`: second watcher on the repository root, startup loads marked in flight.
- `crates/tui/src/ui.rs`: SURFACE palette on every overlay, two-row translator footer, cursor, `[Y] Copy all`, retuned diff tints, relative wrapped watched rows with `● M`/`● N`, `HomeLayout.shortcuts`, guide renderer.
- `crates/tui/src/shortcuts.rs` (new): per-surface key tables.
- `README.md`: seven home blocks, markers, wrapping, live refresh, footer, `Y` copy, `Ctrl+C`, relative watch paths.

### Verification

| Command | Result |
| --- | --- |
| `LC_ALL=C LANG=C cargo fmt --all -- --check` | clean |
| `LC_ALL=C LANG=C cargo clippy --workspace --all-targets --locked -- -D warnings` | clean |
| `LC_ALL=C LANG=C cargo test --workspace --locked` | 27 + 63 + 83 + 2 + 6 + 102 = 283 passed, 0 failed |
| `LC_ALL=C LANG=C scripts/check.sh` | build, clippy, fmt, tests, release build all green |

### Acceptance criteria → evidence

| AC | Evidence |
| --- | --- |
| AC-32 | `ui::should_show_the_full_translator_footer_when_the_modal_is_narrow` (8 hints at 80×24 and 120×40) |
| AC-33 | `app::should_quit_130_when_ctrl_c_is_pressed`, `should_not_copy_when_alt_c_is_pressed`, `should_copy_when_ctrl_y_is_pressed_at_any_time`, `should_copy_the_result_when_the_chord_is_pressed` (Alt+Y), `should_copy_when_y_is_pressed_on_an_empty_input` |
| AC-34 | `ui::should_blink_the_cursor_when_half_a_second_passes`, `should_put_the_cursor_after_the_last_character…`, `should_hide_the_cursor_when_the_language_list_is_open`, `app::should_toggle_the_cursor_when_half_a_second_passes` |
| AC-35 | `ui::should_paint_the_{translator_modal,language_list,folder_prompt,diff_overlay}_with_the_surface_background` (whole interior), `should_mark_added_and_removed_lines_with_glyph_and_background` |
| AC-36 | `app::should_request_a_tree_walk_after_a_repository_event`, `should_refresh_the_tree_when_the_poll_interval_passes`; `tree::should_keep_a_folder_collapsed…`, `should_keep_the_selected_path…` |
| AC-37 | `app::should_refresh_git_when_the_poll_interval_passes_without_an_event`, `should_refresh_git_after_a_watch_event_once_the_interval_passes` |
| AC-38 | `app::should_not_start_a_second_tree_walk_while_one_is_running`, `should_keep_the_rows_when_a_tree_refresh_fails`, `should_mark_the_startup_refreshes_as_in_flight` |
| AC-39 | `app::should_mark_a_{created,modified}_file…`, `should_keep_the_created_marker…`, `should_clear_the_marker_when_the_row_is_selected`, `…when_the_file_is_opened`; `ui::should_mark_a_{modified,created}_watched_file_in_{yellow,green}` |
| AC-40 | `ui::should_render_a_long_watched_path_in_at_most_three_lines`, `should_put_the_full_path_in_the_diff_title` |
| AC-41 | `core::should_store_the_root_when_the_path_is_relative`, `should_join_a_relative_watch_path_to_the_base`, `should_keep_a_parent_component…`, `should_expand_a_leading_tilde…`; `robin::should_resolve_a_relative_watch_path_against_the_repository_root`, `should_expand_a_tilde_watch_path…`; `app::should_resolve_a_relative_watch_path_against_the_repository_root` |
| AC-42 | `ui::should_give_the_shortcut_guide_the_tools_height_at_both_sizes`, `should_lay_the_shortcut_guide_out_in_{two,one}_column…`, `should_show_the_shortcut_guide_for_the_focused_pane` |
| AC-43 | `ui::should_follow_the_overlay_when_one_owns_the_keyboard` (state-level; overlays cover the pane) |
| AC-44 | README diff: `[Y] Copy all`, `Enter` translate, `Ctrl-C` quit, relative watch paths, guard |

### Findings resolved during review

- [medium] git refresh replaced Ready content with Failed → `refresh()` keeps the last good content and reports the cause in the status line.
- [medium] the startup tree walk and git run were not marked in flight → `App::mark_initial_refreshes`.
- [medium] the guide omitted bound aliases (`j`/`k`, `d` on `[2]`, `q`) → added; actions shortened to fit two 17–18 column halves.
- [low] the approved core test name in the log did not match the file → corrected.
- [low] the prompt and the hunk header used `external_text` in single-row slots → `single_line`.

### Open findings / out of scope

- The guide is drawn with the home screen; a full-screen modal covers it. AC-43 is verified through `guide_surface`, and the guide is visible again when the modal closes. A "always on top" guide would fight the translator footer for the same cells.
- Overlay guides list their primary keys, not every alias (the language list also accepts `Home`/`End`, `Delete`, `Ctrl+J/K/N/P`).
- Four `adapters::git` tests fail without `LC_ALL=C` on a Portuguese locale; pre-existing, unchanged, out of scope.
- At 80×24 the one-column guide shows only as many entries as its height allows.

### Not verified

- At the time this section was written no live terminal session had run; liveness rested on the scheduling tests and the watcher wiring. The pty session recorded under "Live terminal verification (2026-12-08)" closed that gap afterwards.
- The 50 000-file fixture from AC-38 was not exercised; the coalescing invariant is tested directly.
- `reviewer`, `security`, and `qa` subagent sessions hit the free-model step/usage limits. The reviewer covered core/adapters/robin/tree/app/run/shortcuts but not `ui.rs`; `ui.rs` and `README.md` were reviewed by the lead. Security completed with no high/critical finding. QA confirmed fmt/clippy/tests; the AC table above is the lead's evidence.

## Live terminal verification (2026-12-08)

Release binary `target/release/robin` run in detached tmux sessions with a real pty.

| Check | Observation |
| --- | --- |
| Home at 120×40 | Seven blocks; `[2]` shows relative paths; git panes live; guide two columns at Tools height |
| Home at 80×24 | Guide one column at Tools height; panes do not overlap; long watched paths wrap to two lines |
| AC-32 | Translator footer shows all eight hints on two rows at 120×40 and 80×24, unclipped |
| AC-28/35 | Capture with escapes contains `48;2;35;43;54` (SURFACE_BG) and `38;2;76;90;110` (border) across every overlay; language list covers the input area opaquely |
| AC-34 | Two captured frames 600 ms apart differ only in the input cell: one has `ESC[7m` (reversed cursor), the other does not |
| AC-28 | `[Y] Copy all` in the result header; `Alt+C` no longer appears |
| AC-36 | Creating `zz-live-test.txt` under the repository root added it to `[1]` and `[2]` within 1.5 s; deleting it removed both rows within 1.5 s |
| AC-39 | The new row showed `● N`; selecting it cleared the marker; appending to it showed `● M` |
| AC-40 | `Enter` on the row opened `Diff — /home/george/Projects/Current/Robin/zz-live-test.txt` (full path) |
| AC-37 | With `--watch` on an unrelated folder, a commit in the repository updated `[1]`, `[4]`, and `[5]` within 1.2 s (`ed8bbe9 second commit`) |
| Working tree | The probe file was removed and `git status --short` returned to the 12 modified + 2 untracked files of this change |

The two throwaway git repositories used for the `--watch` test live under `/tmp/opencode/` and are disposable.
