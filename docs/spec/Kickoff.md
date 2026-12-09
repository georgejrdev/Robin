# Kickoff — Robin

**Started:** 2026-11-30
**Status:** complete — revision 2 approved 2026-12-02; design pass applied in Round 10
**Depth:** MVP — rounds 0–5 and 7 (Round 6 folded into Round 5: distribution is one binary, no lifecycle policy needed for v1)

---

## Round 0 — Framing

**Date:** 2026-11-30

**Inputs inspected before asking**
- Repository: greenfield. Only `.ai-instructions/` (AGPL-3.0-or-later, mandatory written tests, CI gate, `docs/spec`, `docs/design`), `AGENTS.md`, `CLAUDE.md`, `.cursorrules`. No manifests, no code, no README.
- Design: Figma `5GWJWOfktSgpkHQHehPTuf`, page `0:1`, 7 frames at 1280×832: `Home [1] - File tree`, `[2] - Test files monitor` (×3, one with diff overlay), `[3] Tools`, `[3] Tools - Translator`, `[3] Tools - Translator - After click`.
- Panes found: `[1] File tree`, `[2] Test files monitor` (lists `/projectfolder/testfolder/Test1.lang`, `[A] Change the folder being listened to`), `[3] Tools` (`[A] Translator`, `[B]–[E] Future option`), `[4] Git status`, `[6] Git log`, `[ ] System monitor (no interaction)`.
- Overlays found: translator modal (`[1] Original`, `[2] Result`, `[A] Paste here`, `[A] Copy all`, `[ESC] Close`) and a diff overlay whose annotation reads: added lines with a faint green background and `+`, removed lines with `-` and a faint red background.

**Questions and answers**

1. Q: Project type and interview depth?
   A: MVP, 7 rounds (0–5, 7) — accepted.

2. Q: What is Robin?
   A: Accepted the reading — a terminal workbench for localization work inside a repository. *Recorded as an assumption (A1), not yet validated against a real catalog.*

3. Q: Primary user and situation?
   A: Accepted — a developer already inside the repository, on Linux, keyboard-first.

4. Q: The one job?
   A: Accepted — watched folder → changed catalog → translate → copy → diff.

5. Q: What does `[2] - Test files monitor` monitor — catalogs or test files?
   A: Accepted — translation catalogs (`.lang`) discovered under a watched folder; "test" is the label for *files under observation*; `[A]` re-points the watcher root.

6. Q: Success metric?
   A: **"The real metric is whether the roles defined at this initial stage will be fully revamped."**
   → Interpreted as: v1 succeeds if the pane roles defined in this spec survive first contact with real use without a redesign. Interpretation is **not confirmed**; carried to Round 1 as Q1 and to Open Question O1.

7. Q: Non-goals?
   A: Accepted the list, **with a correction**: Robin must still *display* the output of `git log` and `git status`; it does not need interactive elements for drilling into information or performing "creative actions". → git panes are read-only display, not absent.

8. Q: MVP pane set?
   A: Accepted — `[1]`, `[2]`, `[3]` with only `[A] Translator`, `[4]`, `[5]`, system monitor (read-only), diff overlay, translator modal; `[B]–[E]` later.

9. Q: Fidelity to the design?
   A: Accepted — structure and key hints follow Figma; colors and typography follow the terminal theme; the wallpaper is the terminal's transparency, not app-rendered.

10. Q: *(raised by the user, not asked)* — "Git log is `[5]`; I wrote it incorrectly in the design; correct it in Figma and here."
    A: Applied. Figma updated and the spec renumbered.

**Decisions**
- D1: Depth MVP (7 rounds), 10–12 questions per round. — rationale: single user, but four external integrations (filesystem, git, OS metrics, translation API) need interface, security, and failure-mode coverage.
- D2: Robin is a terminal localization workbench. — rationale: every frame converges on one loop; no frame suggests an unrelated tool.
- D3: Primary user is a developer inside the repository on Linux. — rationale: bracketed key hints, `.lang` paths, and git panes are developer artifacts.
- D4: Core loop = watched folder → changed catalog → translate → copy → diff. — rationale: smallest loop that exercises every MVP pane.
- D5: `[2]` lists translation catalogs under a watched folder; `[A]` re-points it. — rationale: `.lang` filenames plus a translator tool; "test files" reads as "files under observation".
- D6: Git panes display `git status` and `git log` output, read-only; no drill-down, no actions. — rationale: user correction; keeps Robin out of git-client scope.
- D7: MVP pane set = the home frame minus `[B]–[E]`. — rationale: matches the design without committing to undefined tools.
- D8: Layout and key hints from Figma; palette and type from the terminal theme. — rationale: a TUI inherits the user's terminal; forcing 15px Inter-style metrics into cells is not achievable or desirable.
- D9: Git log pane is `[5]`. — rationale: user correction of a numbering error.
- D10: No app-rendered wallpaper. — rationale: confirmed by research — background transparency is a terminal-emulator setting; in-grid images require Kitty/sixel and are out of scope.

**Design change applied (outside `docs/spec/`, explicitly requested by the user)**
- File `5GWJWOfktSgpkHQHehPTuf`, page `0:1`: replaced `[6]` with `[5]` in 7 text nodes (`1:114`, `1:139`, `1:911`, `1:996`, `1:1083`, `1:735`, `1:820`) and renamed 7 frames (`1:128`, `1:137`, `1:909`, `1:994`, `1:1081`, `1:733`, `1:818`). Verified: no node name or text containing `[6]` remains.
- Consequence: key numbering is `[1] [2] [3] [4] [5]`, with the system monitor unkeyed. `[6]` is unused and stays unused unless a future pane claims it.

**Research folded in (facts, not decisions)**
- Nov-2026 versions: Bubble Tea v2.2.0 (v2 line, new import path), Ratatui 0.30.2 (still pre-1.0), Textual 8.2.8, Ink 8.0.0.
- Per-line background assertions are only practical with a cell-buffer test backend (Rust `TestBackend` + `insta`).
- Wayland clipboard is first-class only in `arboard` (Rust); Python's `pyperclip` is X11-centric.
- Single static binary: trivial in Go, workable in Rust, weak in Python/TS.
- No stack can paint the design's wallpaper; only Rust (`ratatui-image`) and Python (`textual-image`, Kitty-only) can draw in-grid images.

**Deferred**
- `[B]–[E]` tool definitions — undefined in the design — owner: user — needed by: after v1.
- macOS and Windows support — owner: user — needed by: after v1.
- Write-back of translations into catalog files — owner: user — needed by: after v1.

---

## Round 1 — Constraints

**Date:** 2026-12-01
**Status:** in progress — Q1, Q2, Q3, Q5, Q7, Q9, Q10 and Q12 await answers.

**Questions and answers**

4. Q: Offline behavior — must everything except translation work without network?
   A: **Online for translator** (accepted). → D13.

6. Q: Timeline?
   A: **No limit date.** → D14; acceptance criteria become the schedule.

8. Q: Translation budget / provider?
   A: **"Translator free using cli tool 'translat-shell'."** → D11. No key, no account, no Robin-side billing.

11. Q: Language coverage and RTL?
   A: **"All lang. Translator Initially, English to Portuguese (Brazil) and Portuguese (Brazil) to English."** → D12. `pt-BR` is a canonical code in translate-shell's own table, so the initial pairs are expressible without translation gymnastics.

**Facts established by research (no user input needed)**

- `translate-shell` (`trans`) is **effectively frozen**: latest release **v0.9.7.1, 2023-02-08**; default branch `develop`; last push **2024-12-10**; **117 open issues**; 7.5k stars; license **Unlicense** (public domain, compatible with an AGPL app).
- Requirements: **gawk ≥ 4.0** and **bash or zsh**; `curl`; optional `fribidi` for RTL.
- Engines: Google (default), Bing, Yandex, Apertium, Aspell/hunspell. Engine selectable with `-e`/`ENGINE` or `TRANS_ENGINE`.
- **Google rate-limits intermittently**: open issue #552 (2026-08-24, still open 2026-11-24) reports `[ERROR] Google did not return results because rate limiting is in effect`; users fall back to `export TRANS_ENGINE=bing`. The endpoint recovered on its own in some reports, so this is flaky, not dead.
- The script sets **`READ_TIMEOUT = 2000` ms** internally; issue comments raise it to 10 000 ms by editing the file. A 2 s ceiling is too short for a cold network.
- Useful flags for a programmatic caller: `-b/--brief`, `-no-ansi`, `-no-warn`, `-no-init`, `-s`, `-t`, `-e`, `-dump` (raw API response), `-j` (join args as one sentence), stdin input.

**Decisions**
- D11: Translation delegated to the local `translate-shell` CLI. — rationale: user choice; free, no account, no Robin-operated service. Cost: an unmaintained dependency.
- D12: All languages `trans` supports; modal opens on `en → pt-BR` and `pt-BR → en`. — rationale: user answer; avoids inventing a language list.
- D13: Network required for translation only. — rationale: files, git, and metrics are local; one online operation keeps failure modes isolated.
- D14: No deadline; ACs are the schedule. — rationale: user answer.

**Risks introduced**
- The translation dependency has no maintainer. Mitigation recorded in SPEC §11: adapter behind an interface, engine override, single retry with fallback, verbatim error surfaced.
- Rate limiting is a *normal* state, not an exception: AC-10 must cover it, not just "no network".

**Deferred**
- Whether Robin vendors `trans`/`gawk` or requires them on `PATH` — carried to Q12 below.

---

## Open questions
| Question | Why it matters | Owner | Needed by |
| --- | --- | --- | --- |
| O1: What exactly counts as "the roles being fully revamped" for the success metric? | It is the only stated success criterion; ambiguous wording | user | end of Round 1 |
| O2: Which concrete `.lang` format(s) must be parsed? | If `.lang` is not a real format, the product premise changes | user | Round 3 |
| O3: Which translation provider is configured first? | Determines the adapter, key storage, and cost model | user | Round 2 |

## Assumptions
- A1: Robin's purpose is localization work on `.lang` catalogs — inferred from the design's filenames, translator modal, and catalog diff; validate by opening one real `.lang` file from the user's project.
- A2: The user runs a truecolor terminal on Linux (X11 or Wayland) — inferred from the design's rendering and the repo's environment; validate at first run.
- A3: "Test files monitor" means files under observation, not unit-test files — accepted by the user in Round 0 Q5; validate against the first real folder.
- A4: The success metric means "no pane role is redesigned after real use" — inferred; pending O1.

---

## Round 1b — Remaining constraints (Round 1 complete)

**Date:** 2026-12-01

**Answers** — all recommendations accepted: "Recommendations for all".

1. Q1 success metric → **(c) both**: no pane added, removed, renamed, *and* no pane's responsibility re-scoped, observed after **3 weeks of daily use**. → D15. Open question O1 closed.
2. Q2 operating systems → **Linux only**, first-class X11 + Wayland; macOS buildable, untested; Windows native out. → D16.
3. Q3 terminal matrix → correct at **≥ 120×40**, usable at **80×24**, works in **tmux**, truecolor with 256-color fallback. → D17.
5. Q5 performance → **150 ms** cold start, **300 ms** watch latency, **≤ 2%** idle CPU, **≤ 150 MB** RSS, **50 000-file** repositories, all CI-testable. → D18.
7. Q7 team → **solo with AI agents**; written ACs and golden files are the specification.
9. Q9 privacy → **accepted with three conditions**: engine visible in the modal, no content written to disk or logs, engine overridable in config. → R16, R17, AC-14, AC-15.
10. Q10 inherited repo rules → **AGPL-3.0-or-later, written tests, CI gate, `docs/design/DESIGN.md`, `docs/spec` authority**, unchanged, no exception.
12. Q12 dependency policy → **(a)** require `translate-shell` + `gawk` on `PATH`, detect at startup, report as a missing capability; "single binary" relaxed to "one binary plus `trans`". → D19.

**Decisions**
- D15: Success = no pane role added, removed, renamed, or re-scoped after 3 weeks of daily use. — rationale: user's own metric, made observable.
- D16: Linux only, first-class. — rationale: avoids untestable platform claims.
- D17: ≥120×40 correct, 80×24 usable, tmux supported. — rationale: the design's six panes need space; tmux is where developers live.
- D18: The five performance budgets above. — rationale: each is measurable in CI.
- D19: `trans` + `gawk` are external prerequisites, detected at startup. — rationale: honors the chosen tool; vendoring still needs `gawk`.

**Consequences recorded in SPEC**
- §7 gains layout, privacy, platform bullets; §9 gains performance, team, ownership, and the relaxed distribution claim.
- R16, R17 and AC-14, AC-15 added: engine visibility, engine override, and "no translated content on disk".
- Risk unchanged in kind, sharper in detail: rate limiting is a normal state, so AC-10 must be satisfied by the rate-limit path, not only by "no network".

**Deferred**
- macOS support — after v1.
- Whether to replace `trans` with a native HTTP adapter — revisit only if `trans` breaks irreparably (tracked as risk, not a question).

---

## Round 2 — Stack and architecture

**Date:** 2026-12-01
**Answer:** "Accept all" — every recommendation accepted.

**Questions and answers**

1. Q: Language and TUI framework — Rust/Ratatui vs Go/Bubble Tea v2 vs Python/Textual vs TS/Ink?
   A: **Rust + Ratatui 0.30.2 + crossterm 0.29.0.** Accepted trade-off: slowest to write; pre-1.0 framework.
   Rationale: the deciding ACs are rendering-exact (per-line green/red backgrounds, 80×24 with no overlap) and startup-fast (≤150 ms), which is where Rust is strongest; Python/TS packaging fails the startup budget, and Go's `teatest` asserts strings rather than cells.
2. Q: Dependency pinning for 0.x crates?
   A: Exact pins, committed `Cargo.lock`, deliberate upgrades, golden files re-baselined in the same commit.
3. Q: Concurrency — async runtime or threads?
   A: **Threads + one `mpsc` channel**; no Tokio. Input thread (`crossterm::event::read`), watcher thread, metrics ticker, blocking git tasks, translation worker; UI loop selects on channel + 1 s tick.
4. Q: Git — subprocess or `gix`?
   A: **Subprocess** with fixed argv and 2 s timeout: `git --no-pager status --short --branch`, `git --no-pager log --oneline -n 50`, `-c core.quotepath=false`.
5. Q: Watcher design?
   A: `notify` 9 + `notify-debouncer-full` 0.8, recursive on the chosen root, 200 ms debounce, ignore `.git`, catalog extension comes from config (default `.lang`).
6. Q: Metrics and GPU?
   A: `sysinfo` 0.40 for CPU/RAM; `nvml-wrapper` for GPU when an NVIDIA driver exists, otherwise `GPU: n/a`.
7. Q: Clipboard?
   A: `arboard` 3.7 (X11 + Wayland data-control), explicit in-modal error on failure.
8. Q: Configuration?
   A: **TOML** at `$XDG_CONFIG_HOME/robin/config.toml`; precedence CLI > env > file > default; state/logs under `$XDG_STATE_HOME/robin/`.
9. Q: Crate layout?
   A: Four crates — `core` (domain + ports, no I/O), `adapters`, `tui`, `robin` (composition).
10. Q: Testing toolchain?
    A: `insta` snapshots rendered from `TestBackend`, unit tests on `core`, integration tests against a stub `trans` and temp git repos, no network in CI.
11. Q: Build target?
    A: **glibc** (`x86_64-unknown-linux-gnu`); musl static deferred because `arboard` needs X11/Wayland client libraries.

**Decisions** — D20–D30 as recorded in `SPEC.md` §10.

**Deferred**
- musl static binary — after v1, only if distribution demands it.
- Any Tokio-based rewrite — rejected; would require a recorded SOLID/architecture deviation.

**Notes**
- Nothing in this round is cheap to reverse except crate versions; the language choice sets the shape of every later adapter.
- The four-crate split is an architecture decision forced by the repo's DIP rule, not a preference: it is what makes "the unit runs without I/O" enforceable.

---

## Round 3 — Interfaces and data

**Date:** 2026-12-01
**Answer:** "Recommendations for all, except Q1 and Q8."

**Questions and answers**

1. Q: Does Robin parse `.lang` — keys and values — or treat catalogs as text?
   A: **Neither.** *".lang was just a placeholder; it should process all files in the selected folder."*
   → D5 rewritten: `[2]` lists **every file** under the watched folder, extension-agnostic. D31: no file parsing at all in v1. Open question O2 closes: there is no format to support.
   Consequence: the product premise moves from *localization workbench* to *file-centric workbench with a translator*. The translator stays a first-class tool; it is no longer the definition of the product.
2. Q: Diff source — `git diff` or an in-app diff?
   A: Accepted — `git diff --no-color --no-ext-diff -- <path>`, parsed and rendered by Robin; untracked files show as all-added. → D32.
3. Q: CLI surface?
   A: Accepted — `robin [PATH]`, `--config`, `--watch`, `--engine`, `--version`, `--help`.
4. Q: Key map and the meaning of a double `[A]` binding?
   A: Accepted — `A` is **pane-scoped**; `[1]–[5]` focus, `Tab`/`S-Tab`, `j/k` + arrows, `Enter`, `ESC`, `?`, `q`. → D33.
5. Q: What a `[2]` row shows and in what order?
   A: Accepted — path relative to the watched root + `HH:MM` + change marker, most recently changed first, entries persist until exit.
6. Q: How the watched folder is entered?
   A: Accepted — single-line prompt, `~` expansion, resolved relative to the repo root, inline error keeps the old root, `ESC` cancels.
7. Q: The `trans` invocation contract?
   A: Accepted — `trans -b -no-ansi -no-warn -no-init -e <engine> -s <src> -t <tgt>`, **text on stdin**, no shell, 10 s outer timeout, stderr `[ERROR]` = failure. → D34.
8. Q: Where source/target languages come from?
   A: **Changed.** *"Include two language selector (origin and dest)."* → D12 rewritten: independent **source** and **target** selectors in the modal, defaulting to `en` and `pt-BR`. The configured pair-list cycling (`[S]`) is dropped.
   Consequence: R18 and AC-16 added — the selectors must demonstrably change the `-s`/`-t` argv, verified against a stub `trans`.
9. Q: Paste/copy semantics?
   A: Accepted — paste replaces the input, copy copies the result only, one-line confirmation. → D35.
10. Q: What persists between runs?
    A: Accepted — config only (engine, languages); no session state, nothing from a translation on disk. → D36.
11. Q: File tree semantics?
    A: Accepted — respect `.gitignore`, hide `.git`, no symlink following, lazy-load directories. → D37.
12. Q: Exit codes and error surface?
    A: Accepted — `0` clean, `1` unrecoverable startup, `2` usage; every runtime failure is an in-app state.

**Decisions**
- D5 (rewritten): `[2]` lists all files under a watched folder; `[A]` re-points the root.
- D12 (rewritten): two language selectors, default `en` → `pt-BR`.
- D31: No file parsing in v1 — files are bytes, diffed as text.
- D32: Diff from `git diff --no-color --no-ext-diff`, rendered by Robin.
- D33: `A` is pane-scoped.
- D34: `trans` invoked with argv only, stdin text, 10 s timeout.
- D35: Paste replaces; copy copies the result only.
- D36: No session persistence.
- D37: Tree honours `.gitignore`, no symlinks, lazy loading.

**Superseded**
- A1 (localization premise) — superseded: `.lang` was a placeholder; the product is file-centric.
- The Round 0/2 assumption that the monitored list is extension-filtered — removed from D24.

**New risks recorded in SPEC §11**
- Watching *all* files pulls in build output and huge trees; need `.gitignore` filtering, debounce, and visible watch-limit errors.
- Binary/large files need a size cap and a "not text" state (R19, AC-17).

**Deferred**
- `[B]`–`[E]` tools — still undefined.
- Any format awareness — only if a future tool reads keys.

---

## Round 4 — Quality and security

**Date:** 2026-12-01
**Answer:** "accept all" — every recommendation accepted.

**Questions and answers**

1. Q: Watched-folder scope — inside the repo only, or any path?
   A: **Any absolute path**; `[1]` stays the repo tree; `.gitignore` applies only inside the repo. → D38. Closes O4.
2. Q: Test levels?
   A: Unit on `core`; **integration per adapter** (real temp dir, real temp git repo, stub `trans`, temp XDG dirs); headless TUI tests through `TestBackend` + injected keys; no separate E2E harness. → D39.
3. Q: How rendering is asserted?
   A: **Explicit buffer assertions** for the AC-named properties (row background, pane boundaries at 80×24) plus **one** full-frame home snapshot. → D40.
   Consequence: because the repo treats snapshot edits as test edits needing approval, snapshots are deliberately rare.
4. Q: Coverage gate?
   A: Inherited **80% line + branch on changed code**, no exclusions — including `adapters`.
5. Q: CI jobs?
   A: `cargo build --locked` → `cargo fmt --check` → `cargo clippy -- -D warnings` → `cargo test` with `cargo-llvm-cov` gate → `cargo build --release --locked` → `cargo deny check`. → D41.
6. Q: Diff-parser hardening?
   A: **Property tests** over arbitrary byte input ("never panics, always yields a model"); no fuzz target in v1. → D42.
7. Q: Threat model for untrusted terminal text?
   A: **One audited sanitisation function** strips C0/C1 controls except `\n` and `\t`, applied to tree names, `[2]` paths, git panes, diff content, and `trans` output. → D43, R20, AC-18.
8. Q: Resource limits?
   A: Diff ≤ **2 MiB** / **20 000 lines**; git output ≤ **1 MiB**; NUL byte in the first 8 KiB means binary; explicit "too large"/"not text" states, never silent truncation. → D44, R21, AC-17, AC-19.
9. Q: Secrets?
   A: **None in v1** — no keychain, no env secret, no `.env`; config holds engine, languages, watch path, timeout. → D45.
10. Q: Error-state inventory?
    A: Seven states as first-class UI: not a repo, empty folder, watch limit/permission, `trans` missing, rate limited, timeout/no network, clipboard unavailable. → D46, R22, AC-20.
11. Q: Accessibility bar?
    A: No colour-only meaning (`+`/`-` glyphs stay, plus text markers); focus always visible; screen readers explicitly out of scope. → D47.
12. Q: Performance gate?
    A: `scripts/budget.sh` with `hyperfine` on a 50 000-file fixture; **CI ceiling 400 ms / 600 ms**, spec targets (150/300 ms) verified locally and recorded per release. → D48.

**Decisions** — D38–D48 as recorded in `SPEC.md` §10.

**Notes**
- The repo's own test rules shaped the answers more than preference did: triple coverage, 80% on changed code, "explicit assertions over snapshots", and approval required to touch an existing test.
- D43 is the only security control in v1 that protects the user from the *repository*, as opposed to protecting the repository from the user.

**Deferred**
- Fuzzing the diff parser — revisit if a malformed-diff bug ever ships.
- Screen-reader support — out of scope for a cell-grid UI.

---

## Round 5 — Operations, distribution, lifecycle

**Date:** 2026-12-01
**Answer:** "accept all". Round 6 (distribution and lifecycle) folded in here; a separate round would have repeated these answers.

**Questions and answers**

1. Q: Logging — location, format, rotation, level?
   A: `$XDG_STATE_HOME/robin/robin.log`, plain text, `warn` default, `ROBIN_LOG` to raise, 1 MiB × 3, never contents or translated text. → D49.
2. Q: Terminal state safety and exit codes?
   A: Panic hook + SIGINT/SIGTERM/`Ctrl-Z`/`SIGCONT` restore screen, cursor, raw mode; `q`=0, `Ctrl-C`=**130**, panic=101, startup=1, usage=2. → D50, AC-21.
   Note: this corrects the earlier §7 wording that had `Ctrl-C` exit 0.
3. Q: Telemetry and crash reporting?
   A: **None** — no analytics, no crash upload, no version check. → D51.
4. Q: Diagnostics path?
   A: `robin --diagnostics` prints version, config path, engine, `trans`/`gawk`/`git` presence, terminal capabilities, clipboard backend, watch-root status; never contents. → D52, AC-22.
5. Q: Packaging?
   A: Release tarball (binary + README + LICENSE), `cargo install` for developers, distro packages later. → D53.
6. Q: Versioning and release?
   A: SemVer from `0.1.0`, version in `Cargo.toml`, annotated `v*` tags only, tag validated against manifest, immutable artifacts, notes generated from commit types. → D54.
7. Q: Config compatibility?
   A: `version = 1`, unknown keys warn, missing keys default, no migration machinery. → D55.
8. Q: Config hot reload?
   A: **No** — read once; "restart to apply" if the file changes.
9. Q: Self-update?
   A: **No** — README explains replacing the binary; `--diagnostics` shows the running version.
10. Q: Documentation shipped at v1?
    A: `README.md` (install, prerequisites, key map, Linux-only and GPU-`n/a` limitations), `LICENSE` (AGPL-3.0-or-later), `docs/design/DESIGN.md` only if a SOLID deviation is taken, `docs/spec/` as-is.
11. Q: Remote and container use?
    A: SSH and tmux supported; clipboard failure over SSH surfaces as the clipboard error state; containers not a target.
12. Q: Support commitment?
    A: Bug-report issue template requiring `--diagnostics`; no SLA; security via private advisory.

**Decisions** — D49–D55 as recorded in `SPEC.md` §10; AC-21 and AC-22 added.

**Notes**
- `Ctrl-C` = 130 is a deliberate correction to the earlier spec text; a wrapper script must not read an interrupted Robin as success.
- With no telemetry and no self-update, Robin's only network operation is the translation itself — which makes the privacy claim in §7 checkable rather than aspirational.

---

## Round 7 — Confirmation

**Date:** 2026-12-01
**Answer:** "Accept all, except Q4: I updated figma file to create modal for language selector. Use."

**Questions and answers**

0. *(Finding)* The translator modal bound `[A]` twice — `[A] - Paste here` (`1:1182`) and `[A] - Copy all` (`1:1180`), duplicated in the new selector frame (`4:99`, `4:107`). As drawn, one action was unreachable.
1. Q: Approve the specification?
   A: **Approved.** `SPEC.md` status set to `approved`, date 2026-12-01.
2. Q: Resolve the double `[A]` binding?
   A: **(a) `[V]` Paste here / `[C]` Copy all**, applied to both modal instances. → D56.
3. Q: Rename the `[2]` pane from "Test files monitor" to "Watched files"?
   A: **Yes**, applied to all 8 label texts, 8 groups, and 3 frame names. → D57.
4. Q: Language selectors in the design — record the gap, or add to Figma?
   A: **Neither — the user updated the design.** New frame `4:6` `[3] Tools - Translator - After click - select language` with `[S] - Source language`, `[T] - Target language`, and a language list overlay (`4:110`/`4:111`). → D58; R18, AC-23 rewritten; §5 gains the Language list row.
5. Q: Acceptance criteria coverage?
   A: Accepted; AC-23 added for the selector overlay.
6. Q: "Later" list?
   A: Accepted as recorded in §5.
7. Q: Remaining open questions?
   A: **None.** §12 closed.

**Design changes applied (explicitly authorised)**
- File `5GWJWOfktSgpkHQHehPTuf`, page `0:1`:
  - `[A] - Paste here` → `[V] - Paste here` (`1:1182`, `4:99`)
  - `[A] - Copy all` → `[C] - Copy all` (`1:1180`, `4:107`, trailing space trimmed)
  - `[2] - Test files monitor` → `[2] - Watched files` (texts `1:22`, `1:166`, `1:762`, `1:847`, `1:938`, `1:1023`, `1:1110`, `4:43`; groups `1:110`, `1:163`, `1:759`, `1:844`, `1:935`, `1:1020`, `1:1107`, `4:40`; frames `1:129`, `1:725`, `1:810`)
  - Language codes normalised to what `trans` accepts: `EN` → `en`, `PTBR` → `pt-BR` (`4:100`, `4:108`, `4:2`, `4:4`), and the `[T]` label separator made consistent (`[T] - Target language:`)
- Verified afterwards: zero nodes containing `Test files monitor`, `[A] - Paste`, or `[A] - Copy`.

**Decisions**
- D56: Modal keys `[V]`/`[C]`; no key is bound twice on one screen.
- D57: Pane `[2]` is "Watched files".
- D58: Language list overlay is MVP, per design frame `4:6`.

**Approval**
- `docs/spec/SPEC.md` — **Status: approved**, 2026-12-01, 23 acceptance criteria, 58 decisions, 0 open questions.

---

## Kickoff close — revision 1

**Closed:** 2026-12-01 (reopened 2026-12-02 as Round 8: scope expansion to the full language list)

- Rounds run: 0, 1 (+1b), 2, 3, 4, 5 (with 6 folded in), 7. Round 6 was not skipped silently — it was merged into Round 5 and recorded there.
- Nothing outside `docs/spec/` was written except the Figma corrections the user requested (`[6]`→`[5]` on 2026-11-30; `[V]`/`[C]`, pane rename, and language codes on 2026-12-01).
- Every remaining branch is either decided (D1–D58) or recorded as deferred in §5 "Later".

---

## Round 8 — Language table and `-b`

**Date:** 2026-12-02
**Trigger:** post-approval user message: the selector must offer every language the translator supports, displayed by a friendly name that maps to the code the translator expects; `trans` is verbose by default and must always be run with `-b`.
**Answer:** instruction received with the full `trans -list-all` output; recommendations applied provisionally — verdict pending on O5–O8.

### Why this reopens the spec

Revision 1 said "every language `trans` supports" (D12) without a concrete set. That was an untestable claim: no number, no fixture, no display rule, no mapping. The user's message replaces it with 159 concrete pairs, which changes four things at once:

1. **A data contract** — display name → code, where the code is exactly what the tool expects.
2. **A volume problem** — 159 entries do not fit in any overlay (D65), so the overlay needs filtering and scrolling, which the design frame does not depict.
3. **A rendering problem** — the third column of `-list-all` is an endonym; eight of them (Arabic, Hebrew, Urdu, Pashto, Persian, Sindhi, Uyghur, Yiddish) are RTL and would reorder inside a cell grid (D61).
4. **An output-parsing problem** — `-b` is load-bearing, not cosmetic (D64).

### Findings recorded

- **`pt` vs `pt-BR`.** The user's example used `trans -b en:pt`, but `-list-all` reports only `pt-BR` and `pt-PT`. Resolution: the selector offers only what `-list-all` reports (D67); `pt` remains valid in `config.toml` because `trans` accepts it as an alias, and the adapter never normalises or strips a subtag. If the UI offered `pt` it would be inventing a code the tool did not report.
- **Verbose is a functional defect, not a preference.** Without `-b`, `trans` prints source text, pronunciation, and alternatives. That breaks the one-block `[2] Result` panel and the 10 s timeout assumption. The spec already carried `-b` in D34; it is now a tested invariant (R24, AC-26) rather than a detail of an argv string.
- **159 is the exact count** of the pasted output, verified by counting the rows written into Appendix A.
- **A runtime `trans -list-all` call would blow the startup budget.** `trans` is a large `bash` script sourcing `gawk`; ~150–400 ms of subprocess is most of the 150 ms budget, and doing it lazily would make the first `[S]` press depend on an unversioned column-aligned format.
- **The design's language overlay is a placeholder.** Frame `4:110` is an empty rectangle whose only content is the text `LIST HERE` (`4:111`) — no filter line, no rows, no scroll affordance. The one screen this round is about has no visual reference yet (O8).
- **The modal headers still show raw codes.** `[S] - Source language: en` (`4:100`) and `[T] - Target language: pt-BR` (`4:108`), which contradicts the friendly-name display just agreed (O8).
- **`[2]` mock rows still show `.lang` filenames.** `/projectfolder/testfolder/Test1.lang` and variants (`4:47`–`4:75`), which contradicts D5 ("all files") and invites an implementer to add an extension filter (O9).

### Questions and recommendations

1. Q: Where does the language table come from — embedded, or parsed from `trans -list-all` at first open?
   → **Embedded at build time from a committed fixture**; no runtime call. Rationale: startup budget, determinism in CI, and a tool that is frozen upstream. *Applied provisionally — O5.*
2. Q: What exactly is displayed?
   → `Portuguese (Brazilian) (pt-BR)` in the list; the modal header shows the friendly name only (`[T] Target: Portuguese (Brazilian)`), because the header is space-constrained. *D60.*
3. Q: Is the endonym shown?
   → **Never rendered**, indexed for search only. Eight languages would render as scrambled rows. *D61 / O6.*
4. Q: Does the chosen pair persist?
   → **Session-only**; the config file supplies the defaults. Rewriting TOML would destroy comments and makes Robin an implicit writer. *D62 / O7.*
5. Q: What if `config.toml` holds a code that is not in the list?
   → Warn, fall back to the default, keep launching. A typo is not a startup failure. *D63, AC-28.*
6. Q: How does one reach entry 143 of 159?
   → Incremental, case- and diacritic-insensitive filter over code, English name, and endonym; `j`/`k`/arrows; `Enter` selects; `ESC` restores the previous value; the overlay opens scrolled to the current value. *D65, D66, AC-27.*
7. Q: What is the value passed to `trans`?
   → The code, verbatim, via `-s` / `-t`. No normalisation, no case folding, no subtag stripping. *D67, AC-25.*
8. Q: Is `-b` a requirement or a convention?
   → **Requirement**, asserted by a stub that records argv. *R24, AC-26.*
9. Q: Does the design need to change?
   → The overlay's structure (frame `4:110`/`4:111`) survives; what it lacks is a filter hint. The modal headers still read `en` / `pt-BR`. *O8 — pending your call.*
10. Q: Is the language list now part of the accepted scope, with its own acceptance criteria?
    → Yes: Appendix A is the display contract, R23/R24 the requirements, AC-24–AC-28 the checks. *Applied provisionally.*

### Decisions

- **D59** — 159-language table embedded at build time from a committed `trans -list-all` fixture; never queried at runtime.
- **D60** — Display format `<English name> (<code>)`; the code is the value passed to `trans`.
- **D61** — Endonyms indexed for search, never rendered.
- **D62** — Selected pair is session-only; config supplies defaults.
- **D63** — Unknown code in config warns and falls back; never blocks startup.
- **D64** — `-b` on every invocation; stub test asserts it.
- **D65** — Overlay scrolls, opens at the current value, keeps selection visible.
- **D66** — Incremental filter over code, English name, and endonym.
- **D67** — Codes exactly as `-list-all` reports them; short aliases accepted in config only.
- **D12 amended** — "every language `trans` supports" became "the 159 languages of Appendix A".

### Changes applied to `SPEC.md`

- Header: **Status: draft — revision 2, awaiting approval**; revision 1 approval retained with its date.
- §5: Translator modal labels now show friendly names; Language list row specifies 159 entries, the display format, filtering, and navigation.
- §6: **R23** (complete 159-language set with name → code mapping) and **R24** (`-b` mandatory).
- §7: engine bullet now states verbose-by-default; new **Languages** bullet pins the embedded table and code-only invocation; diagnostics reports table size and parity with the installed tool.
- §8: **AC-24–AC-28** (set equality with the fixture, `pt-BR` in argv, `-b` in argv plus brief output, filter behaviour, unknown-code fallback).
- §10: D12 amended; **D59–D67** added.
- §11: three new risks — column-aligned format with no machine form, table drift, subtag stripping.
- §12: revision 1 closed; **O5–O8** opened for the four judgement calls.
- **Appendix A**: all 159 code → display name pairs, verified at 159 rows.
- §13: revision 2 row.

### Still open

- **O5** embedded vs runtime-parsed table — recommendation: embedded.
- **O6** endonyms search-only — recommendation: yes.
- **O7** session-only selection — recommendation: session-only.
- **O8** the design's language overlay is a `LIST HERE` placeholder (`4:110`/`4:111`) and the modal headers still show `en` / `pt-BR` — recommendation: populate the overlay with a filter line, sample rows, and a scroll hint, and switch both headers to friendly names. Mechanical work, but it is design content, so it needs your go-ahead.
- **O9** the `[2]` mock rows still show `Test1.lang` filenames — recommendation: replace two with non-`.lang` examples (`main.rs`, `settings.toml`), since the pane lists every file.

### Deferred

- A "recently used" or "favourite" language section — not in the design, not needed at 159 entries with a filter.
- Language auto-detection (`-s auto`) — `trans` supports it, but the design has two explicit selectors and a detected source changes what the user sees; revisit later.
- Any language-list caching on disk — the table is in the binary.

---

## Round 9 — Overlay sizing, scrollbar, and the design's rank

**Date:** 2026-12-02
**Answer:** "Regarding the use of only `pt`, the absence of a scrollbar in Figma, and the use of `pt-BR` in Figma — please disregard these. The decisions made here in the code should take precedence; Figma serves merely as a guide. You may update the Figma file later… The screen that lists the languages should indeed include a scrollbar and does not need to be constrained by the height defined in Figma; instead, its maximum height should be 64px less than the height of the element immediately behind it. Please proceed."

### What this settles

1. **Figma is demoted to a guide** (D70). The `pt` / `pt-BR` header mismatch, the absent scrollbar, and the fixed list box are no longer blockers — the spec defines behaviour and the design follows afterwards. O8 and O9 are dismissed, not deferred.
2. **The scrollbar is a requirement** (D69, R26, AC-30), not a design omission.
3. **The list height is derived, not fixed** (D68, R25, AC-29): `max_height = modal_height − 4 rows`, which is the user's 64 px at the design's 16-px cell pitch.

### Measurement taken before encoding the rule

- Translator modal (`Group 13`, `4:88`): **1096 × 680** at `(92, 76)`.
- Current list box (`Rectangle 16`, `4:110`): **256 × 432** at `(512, 199)`.
- Cap under the new rule: `680 − 64 = 616` design-px. The drawn 432-px box is *inside* the cap, so the design does not contradict the rule — it simply stops short of it, which is why the rule, not the box, is what the implementation follows.

**Interpretation recorded:** 64 px ÷ 16 px per cell = **4 rows**. The design's list rows are spaced 24 px apart, so an implementer could read 64 px as 2.67 rows. The spec uses **4 rows** because 64/16 is exact and matches the design's smallest type rhythm; this is the one number in revision 2 that is an interpretation rather than a measurement, so it is stated in §7 and here rather than buried in a rendering constant.

### Decisions

- **D68** — List height = `modal_height − 4 rows`, floored at 5 visible rows, full-modal fallback below 9 rows; never the design's fixed box.
- **D69** — Scrollbar whenever the filtered set exceeds the viewport, never when it fits; thumb proportional to `visible/total`.
- **D70** — Figma is a guide; on conflict the spec wins and the design is corrected afterwards.

### Changes applied to `SPEC.md`

- §5: Language list row now carries the sizing rule and the scrollbar.
- §6: **R25** (size from the modal) and **R26** (scrollbar).
- §7: new **Language overlay sizing** bullet, including the 4-row inset, the 5-row floor, and the below-9-row fallback.
- §8: **AC-29** (120×40 and 80×24 geometry, nothing clipped) and **AC-30** (thumb proportional, `End` reaches `Zulu`, scrollbar hidden when 3 entries remain).
- §10: **D68–D70**.
- §11: two new risks — a ~20-row modal at 80×24, and an implementer copying the design's 432-px box.
- §12: O5–O9 resolved; *no open questions*.
- §13: approval row.
- Header: **Status: approved**, 2026-12-02 (revision 2).

### Deferred (design only, not behaviour)

Queued for a later Figma pass under D70, in this order:
1. Populate frame `4:110`/`4:111` with a representative slice: a filter line, ~8 rows in `Portuguese (Brazilian) (pt-BR)` form, and a scrollbar glyph.
2. Resize the box to `modal − 64 px` (616 px) so the design matches the rule it is illustrating.
3. Switch headers `4:100` / `4:108` to `English` / `Portuguese (Brazilian)`.
4. Replace two `[2]` sample rows with non-`.lang` names.

---

## Kickoff close — revision 2

**Closed:** 2026-12-02

- Final state after the 2026-12-03 fix: 31 acceptance criteria (AC-31), 71 decisions (D71), 0 open questions.
- Rounds run overall: 0, 1 (+1b), 2, 3, 4, 5 (6 folded in), 7, 8, 9. Nothing was skipped silently.
- Files written: `docs/spec/SPEC.md`, `docs/spec/Kickoff.md`. No other repository file was created or modified.
- Figma was modified only on explicit request (2026-11-30, 2026-12-01, and the revision-2 design pass in Round 10).

---

## Round 10 — Design pass applied

**Date:** 2026-12-02
**Trigger:** "proceed" — execute the design updates queued under D70.

### What was applied to Figma (`5GWJWOfktSgpkHQHehPTuf`, page `0:1`)

1. **Language list rebuilt** in frame `4:6`: `Rectangle 16` renamed *Language list (159)*, resized from 256×432 to **256×560**, moved to `y=180`.
2. **Placeholder gone:** the `LIST HERE` text became `159 languages · type to filter`.
3. **21 sample rows** in the agreed format (`Portuguese (Brazilian) (pt-BR)`, `Serbian (Latin) (sr-Latn)`, …), first row selected with a band and `›`.
4. **Scrollbar** drawn as a track plus a proportional thumb (21 of 159), matching D69.
5. **Footer hint:** `↑↓ move · Enter select · ESC cancel`.
6. **Headers** in both selector frames (`1:1073`, `4:6`) now read `[S] Source: English` / `[T] Target: Portuguese (Brazilian)`.
7. **`[2]` samples** no longer imply an extension filter: 7 rows per frame cycle through `main.rs`, `settings.toml`, `README.md`, `notes.md`, `Cargo.toml`, `build.log`, `lib.rs`; the deliberate overflow example (`Test1adsasdsadadsadasdsadas.lang`) is preserved as the truncation demo in all 8 frames.

### Defect found by rendering, then fixed

The first version centred the list in the modal (`y=108`, height 616) and **covered the `[2] - Result` label**. A screenshot of the frame showed it. Re-anchoring to `y=180` — immediately below the header row, which ends at 176 — and letting the height fall to 560 fixed it, and the second screenshot confirms all six modal labels are visible.

This is why §7 and D68 now say the cap is a **maximum, not a target**, and that the list anchors below the header row. A rule about height, applied without a rule about origin, produced a working size and a broken screen.

### Numbers

| | |
| --- | --- |
| modal | 1096×680 at (92, 76) |
| cap (`modal − 64px`) | 616 |
| applied height | 560 (space below the header row, 16 px above the modal's bottom edge) |
| visible rows | 21 of 159 |
| thumb | 68 px of a 512 px track |

### Verification

- `LIST HERE` nodes remaining: **0**.
- `Test1.lang` nodes remaining: **0**; overflow sample intact in 8 frames.
- Header labels: **4** nodes, all in the friendly form, widths 107 and 189 px — both clear of the list (`x=512`).
- Screenshots at 1280×832 reviewed before and after the re-anchor.

### Note on the process

The first edit pass grouped sample rows by their parent, which in this file is a per-row group, not the frame — every row became `main.rs`. It was caught by reading the returned mutation list, then fixed by grouping on the enclosing frame. Recorded because the same mistake will recur in any Figma edit that assumes a flat hierarchy.





## Round 11 — Implementation pass

**Date:** 2026-12-03
**Trigger:** build revision 2 in code.

### What was built

| Crate | Responsibility |
| --- | --- |
| `core` | Language table (159 entries) and selector search, sanitisation gate, unified-diff parser with caps, config validation, git status/log models, translation request/result, watch event vocabulary, and the `catalog`/`clipboard`/`monitor`/`files`/`git`/`translator`/`watcher` ports. No I/O. |
| `adapters` | TOML reader, `git` CLI, `trans` CLI, `notify` watcher, `ignore`-based catalog, `arboard` clipboard, `sysinfo` monitor, `std::fs` file probe, and one hardened subprocess runner shared by git and trans. |
| `tui` | State machine (`app`), rendering (`ui`), terminal lifecycle and threads (`run`), repository tree model, language-list model. |
| `robin` | CLI and environment parsing, configuration precedence, diagnostics, logging, composition. |

### Decisions taken while implementing (now part of the contract)

1. **D67 alias rule is enforced in `core`, not the CLI.** `resolve_code` accepts a bare primary subtag (`pt`, `zh`) only when the table carries a regional variant, and passes it verbatim to `trans`. `xx` still warns and falls back (AC-28). The selector never invents an alias (D67).
2. **`-` is rejected at the boundary.** `Engine` and `LanguageCode` both return `LeadingDash` for a value that starts with `-`, so no configured value can be read as an option by `trans` or `git`.
3. **The diff cap lives in `core`.** `MAX_DIFF_BYTES = 2 MiB` and `MAX_DIFF_LINES = 20 000` are enforced by the parser, not the adapter, so every caller gets the same limit (D44). The adapter asks git for `--no-color --no-ext-diff -- <path>`.
4. **`[1]` and `[2]` use different walkers on purpose.** `[1]` uses the `ignore` crate with `.gitignore` respected (D37); `[2]` lists every file under the watched root except `.git`, with no `.gitignore` filter (R2, D24). The asymmetry is intentional and tested.
5. **Spawn is retried on `ETXTBSY`.** Replacing a script or binary while Robin starts is normal on Linux; the runner retries up to 20 times before reporting a spawn error.
6. **The config key set is closed.** `version`, `engine`, `source_language`, `target_language`, `watch_root`, `timeout_seconds`; anything else warns and is ignored (D55).
7. **GPU is `sysinfo`'s `gpu` feature.** No vendor SDK is linked; `Gpu::Unavailable` renders `n/a` (D25).
8. **Modal keys are unambiguous.** `Enter` translates and a paste translates; `Alt+V`/`Ctrl+V` paste; `Alt+C`/`Ctrl+Y` copy; `Alt+S`/`Alt+T` open the selectors; `ESC` closes. `[A]` is never bound twice (D56).
9. **The language list sorts by English name and filters on printable input.** Arrows, `PageUp`/`PageDown`, `Home`/`End`, and `Ctrl+J`/`K`/`N`/`P` move the selection. Plain `j`/`k` **type into the filter** instead of moving, so a user can filter `japanese` without a modifier. This is a deliberate deviation from vim convention; AC-27 requires typing to filter.
10. **Overlay geometry is derived, never fixed.** Height is `min(space below the left panel's header, modal_height − 4)`, floored at 5 and capped by the panel body; below a 9-row modal it fills the body. List rows are the overlay height minus three (border + filter row). The overlay is anchored inside the source panel, so `[2] - Result` and `[T]` stay visible (D68, AC-29).
11. **The language table is generated, not typed.** `scripts/generate-language-table.sh` rebuilds `core/language/table.rs` from the committed `core/fixtures/trans-list-all.txt`; a test asserts the table is set-equal to the fixture and counts 159 (D59, AC-24).
12. **Diff text is sanitised twice.** `git diff` stdout is decoded as bytes, so `ui` runs `external_text` again before rendering, even though the domain normally sanitises at construction.

### Verification

- `cargo test --workspace`: 223 tests (24 `robin`, 63 `adapters`, 76 `core` unit, 2 `core` properties, 6 `core` integration, 52 `tui`).
- `cargo clippy --workspace --all-targets -- -D warnings`: clean.
- Live pty run at 80×24 and 120×40: `q` exits 0, `Ctrl-C` exits 130, alternate screen and cursor restored, a file created during the run appears in `[2]`, `[4]`/`[5]` match git, and `d` renders the working-tree diff with `+`/`-` lines.
- `robin --diagnostics` prints the version, config path, engine, tool paths, language counts (159/159), terminal capabilities, clipboard backend, and watch-root status.

### Review fixes (same day)

An independent review and security pass found six defects; all were fixed and covered by tests:

1. **`Ctrl-Z` did not suspend.** Raw mode clears `ISIG`, so the key arrives as `Char('z')+CONTROL`, not `SIGTSTP`; only `Ctrl-C` was special-cased. `run.rs` now routes the key to `Message::Suspend`, keeping the signal thread for an external `kill -TSTP`. Verified in a pty: state `T`, then `S` after `SIGCONT`.
2. **The modal's `[V]`, `[C]`, `[S]`, `[T]` hints typed letters.** The design's hints are plain keys, but the modal is also a text field. Plain keys now act only while the input is empty; once there is text they type. The Alt/Ctrl chords always act. This satisfies AC-9 and AC-23 without making `v`/`c`/`s`/`t` untypable as a first character.
3. **Scrolling `[5]` clamped `[4]`'s offset.** A copy-paste line in the `GitLog` arm of `move_focused` was removed.
4. **A closed terminal left the process polling forever.** `event::poll`/`event::read` errors now exit 1, and the loop checks `terminal.size()` so a dead terminal is not redrawn into.
5. **The log could receive control characters, and was world-readable.** `Logger::log` now runs every message through `external_text` and strips newlines/tabs, and the file is created with mode `0600`.
6. **A file name could forge rows with `\n`/`\t`.** `sanitize::single_line` was added for one-row values and is used by the tree and the watched list; multi-line messages keep `external_text`.

7. **AC-8's RAM figure did not visibly change.** A tenth of a gibibyte is too coarse for normal activity, so the monitor now shows whole MiB (`6968 MiB / 11838 MiB`); two samples 2.5 s apart differ in both CPU and RAM.

Two smaller fixes: the panic hook is installed before raw mode is entered, and `q` no longer waits for a bounded translation by joining the worker.

### Contract reconciliation (same day)

Two places where the written contract and the code disagreed were resolved by implementing the contract, not by weakening it:

- **`Ctrl+N`/`Ctrl+P` now move the language-list selection**, alongside `Ctrl+J`/`Ctrl+K` (Kickoff item 9). They are explicit arms before the printable-character filter, so plain `n`/`p` still type.
- **An untracked file now opens as an all-added diff** (Kickoff D32). `git diff` ignores untracked paths, so the adapter checks `git ls-files --error-unmatch`; when the path is untracked it runs `git diff --no-index -- /dev/null <path>` and parses the result. `--no-index` exits 1 when the files differ, which the adapter accepts. Verified live: `d` on `new.txt` shows `+hello` and `+world`.

### Hardening pass (same day)

`cargo audit` scanned 295 locked dependencies against 1596 advisories and reported **0 vulnerabilities**. The four low/info security findings were then fixed, with regression tests:

1. **A timed-out child could leak reader threads.** The child now runs in its own process group (`process_group(0)`); `stop` kills the group through safe `rustix` (`kill_process_group`), and the readers report through a channel with a one-second grace instead of an unbounded `join`. A test starts a background `sleep` that inherits stdout and asserts it is gone after the timeout.
2. **A FIFO swapped in after `metadata` could block the probe.** `FsFiles::probe` opens with `O_NONBLOCK` and `fstat`s the opened handle, so the type cannot change after the check and a FIFO returns `NotAFile` immediately. A test creates a FIFO and asserts the probe returns without blocking.
3. **A listing had no entry cap.** `MAX_CATALOG_ENTRIES = 50_000` is enforced while walking; exceeding it returns `CatalogError::TooManyEntries` with a "watch a smaller folder" message instead of growing without bound. A test drives the helper past the cap.
4. **Bidi and zero-width characters survived in one-row values.** `single_line` now also strips Unicode `Cf` characters (bidi controls, zero-width joiners, BOM, soft hyphen, tag characters) and is used for tree names, watched labels, branch names, and git status/log entries. Right-to-left letters are untouched.

The probe still runs on the UI thread: a very slow network filesystem can delay a redraw, but the FIFO/TOCTOU block is gone. That remaining latency is recorded below rather than hidden.

### Diff repository resolution (2026-12-03)

A live report: started in the Robin repository and watching `/home/george/Projects/Current/T` with `--watch`, opening `fodase.txt` showed "outside the repository; git has no diff for this file", although `git -C /home/george/Projects/Current/T diff -- fodase.txt` printed the change.

Root cause: `Runtime` captured the startup `repo_root`, and the worker relativised every diff against it (`repo_relative`). `--watch` and `[A]` only change `watch_root` (D38), so a file in a different repository could never be relativised and was rejected before `git` ran.

Fix (D71, AC-31): the `Git::diff` port now takes the absolute path and the adapter resolves the repository that contains it with `git -C <parent> rev-parse --show-toplevel`, then runs the diff relative to that root. `[1]` tree diffs and the `[4]`/`[5]` panes still use the session repository. A path outside every repository still maps to the "outside" state. Tests: a file modified in a second repository is diffed while the adapter is rooted in the first; a file outside git returns `NotARepository`. Verified live: the same `T/fodase.txt` repro renders `+ASAssa`, and a file under `/tmp/opencode/notrepo` still shows the "outside" state.

### Release pipeline and git hardening (2026-12-03)

The `Whatsapp-Wrapper` release workflow was the reference (tag trigger, manifest-version check, `softprops/action-gh-release`), but the repository's own `.ai-instructions/core/ci-cd.md` requires validation and publication to be separate workflows. The adapted pipeline therefore has two files:

- **`ci.yml`** — `pull_request` and `push` to `main`; checkout with `persist-credentials: false`, cargo registry cache keyed on `Cargo.lock`, and `scripts/check.sh`.
- **`release.yml`** — `v*` tags only; reads the version from `cargo metadata`, validates it against the tag, runs the same `scripts/check.sh`, packages with `scripts/package.sh`, uploads the artifact with `if-no-files-found: error`, and publishes with the preinstalled `gh release create` (no third-party action). `permissions: contents: write` is scoped to the release job; the workflow default is `contents: read`. `concurrency.cancel-in-progress` is `false`, and a re-run is a no-op when the release already exists.
- **`scripts/check.sh`** — the single local/CI command: locked build, clippy `-D warnings`, fmt check, workspace tests, release build.
- **`scripts/package.sh`** — `robin-<tag>-x86_64-unknown-linux-gnu.tar.gz` with the binary, `README.md`, and `LICENSE`, plus a `.sha256` generated inside `dist/` so `sha256sum -c` works after download. Honours `CARGO_TARGET_DIR`.
- **`rust-toolchain.toml`** — pins `1.95.0` with clippy and rustfmt, so the workflow does not hardcode a second copy of the version. The runner is `ubuntu-22.04` (glibc 2.35) for a portable binary.

Git queries were hardened for the wider set of repositories a diff can now reach (D71): `--no-textconv` (a repository-configured textconv command is not executed), `-c core.fsmonitor=false`, `--literal-pathspecs` (a file named `:(icase)x` is a name, not a pattern), and removal of inherited `GIT_DIR`/`GIT_WORK_TREE`/`GIT_INDEX_FILE`/`GIT_OBJECT_DIRECTORY`/`GIT_ALTERNATE_OBJECT_DIRECTORIES`/`GIT_EXTERNAL_DIFF`/`GIT_CONFIG`/`GIT_CONFIG_COUNT`. A missing parent directory now maps to `NotARepository` instead of a raw git failure, and a bare repository does too.

Residual: `git diff` still applies a repository-configured **clean filter** to the worktree side; `--no-textconv` does not disable it, and disabling all filters would break Git LFS and similar setups. A watched repository is therefore trusted for its own filter configuration, and the README states this. D41's coverage and `cargo deny` gates are not wired yet; CI covers build, fmt, clippy, tests, and the release build. The human-guide license section is not applicable because this project has no `docs/human_guide/`.

### Known residual risk

One-row values (file names, watched labels, branch names, git status/log entries) now pass through `single_line`, which strips C0/C1 **and** Unicode `Cf` characters, so a hostile file name can no longer reorder or hide glyphs. Multi-line content (diff bodies, translated text) still uses `external_text`, which preserves `Cf` to keep right-to-left text intact (D43); a crafted multi-line value can reorder glyphs inside its own block, but cannot emit a terminal control sequence. The terminal title and other control sequences are still neutralised (AC-18).

---

## Round 12 — Liveness, discoverability, and modal polish

**Date:** 2026-12-07
**Trigger:** post-approval user report, quoted verbatim (Portuguese):

> Translator deve indicar os atalhos completos para a realização da operação. Aliás, control + c pra copiar é um erro poís crasha o programa, escolha outra letra no lugar do C. Indique também que deve pressionar enter para traduzir. Adicione um cursor piscando no 'write or paste here' para indicar que já pode escrever logo de cara.
>
> nos modais que abrem sobrepostos, mude a cor de seu background para um cinza mais azulado, para dar contraste.
>
> File tree e todos os outros blocos devem atualizar sempre que houver alterações, atualmente só funcionam reabrindo o programa, com exceção do watched files.
>
> Adicionar um bloco na terceira coluna, abaixo do Git Log, da altura do TOols e System monitor, só para mostrar atalhos de navegação do projeto. Atualmente o usuário só sabe as coisas por tentativa e erro. Pode ser também um bloco que muda as instruções de navegação pelo contexto do bloco selecionado. Por exemplo, file tree permite expandir e retrair pastas com as setas, deve ser explicitado, porém isso não faria sentido no watched files. Enfim, guia de atalhos situacionais.
>
> Suportar path relativo no watched files
>
> Quebrar linha do watched files quando o nome do arquivo for maior que o espaço que tem para ser renderizado em no máximo 3 linhas para exibir o nome do arquivo completo.
>
> Watched files não está indicando que um arquivo foi alterado.

**Answer:** all 12 recommendations accepted; "Prossiga com a recomendação."

### Findings before asking

- `[C] Copy all` (`ui.rs`, `draw_result_panel`) is a plain-key hint, but `Ctrl+C` is a global quit (`app.rs`, `on_key`, exit 130). The copy chords are `Alt+C`/`Ctrl+Y`; the label invited the one key that exits.
- `draw_translator` uses `Clear` and the terminal's default background; only the border and the title are styled. The language overlay, the folder prompt, and the diff overlay have the same gap.
- `Runtime::run` sends `Action::LoadTree` once at startup. `TreeState::new` rebuilds from scratch and loses `collapsed`, `selected`, and `offset`; no refresh action exists.
- `App::on_tick` refreshes git only when `git_dirty` is set by a watch event. `.git` is filtered by the watcher (`adapters/watch.rs`), so a commit made outside Robin never sets it; a watch root outside the session repository never sees repository changes at all.
- `[2]` renders `catalog::label(path)` — the absolute path — with no change marker and no wrapping (`ui.rs`, `path_line`). `App::on_watch` reorders a modified file to the top but stores no state the renderer can use.
- Round 3, Q5 already accepted "path relative to the watched root + `HH:MM` + change marker, most recently changed first". The implementation shipped none of it. Revision 3 restores the relative path and the marker and supersedes the `HH:MM` column (D79) because the 3-line wrap needs the width.
- `App::on_prompt_key` joins a relative path with `std::env::current_dir()`, while the prompt label says "absolute path"; `Config::apply_watch_root` rejects relative values; `main.rs` already absolutises `--watch` against the cwd. Three different rules for the same concept.
- A third block in the right column has no model: `HomeLayout` has six rectangles, `Pane` has five variants, and the right column is a two-part split.
- The repository's documentation rules keep `docs/spec` in English; the conversation stays in Portuguese.

### Questions and answers

1. Q: Which key replaces `C` for copy?
   A: **`Y`** — `[Y] Copy all`, `Alt+Y`/`Ctrl+Y`, plain `y` while the input is empty; `Alt+C` removed; `Ctrl+C` stays quit 130 and is labelled quit everywhere. → D72.
2. Q: How complete are the translator hints?
   A: **A permanent two-row footer inside the modal** with the full key set. No hidden help layer. → D73.
3. Q: What kind of blinking cursor?
   A: **Software block cursor at 500 ms** — placeholder when empty, end of text when not, hidden while the language list is open. → D74.
4. Q: Which modals get the bluish-gray background?
   A: **All overlapping surfaces**, one palette: `Rgb(35, 43, 54)` background, `Rgb(220, 227, 236)` foreground, `Rgb(76, 90, 110)` border; diff `+`/`-` tints adjusted. → D75.
5. Q: How often should the panes refresh?
   A: **Balanced** — tree on watch events under the repository root plus a 5 s poll; git status/log on events plus a 2 s poll; coalesced; last good data kept on failure. → D76.
6. Q: Do refreshes continue while a modal is open?
   A: **Yes.** The data behind the overlay is current when the overlay closes. → D77.
7. Q: What survives a tree refresh?
   A: **Collapsed directories, the selected path (or nearest), and the scroll offset.** → D78.
8. Q: How is a changed watched file marked?
   A: **`● M` yellow for modified, `● N` green for created, persistent until the row is selected or opened**; no `HH:MM`. → D79.
9. Q: How is a long watched path shown?
   A: **Relative to the watched root, wrapped to at most 3 lines**, cursor on the first line, continuations aligned, `…` on the third line if still too long; the full path is in the diff title. → D80.
10. Q: Against what is a relative watched path resolved?
    A: **The repository root** (the start directory outside a repo), with `~` expanded, for `--watch`, `watch_root`, and `[A]`; config accepts relative paths. → D81.
11. Q: How does the shortcut pane fit its information?
    A: **Two compact columns** under a context title, at the height of Tools and the system monitor; one column at narrow widths; no new key. → D82.
12. Q: Which context does it follow?
    A: **The active surface** — the focused home pane, or the diff/translator/language list while one owns the keyboard. → D83.

### Decisions

- **D72** — Copy is `[Y]`; `Alt+Y`/`Ctrl+Y` at any time, plain `y` only while the input is empty; `Alt+C` removed; `Ctrl+C` remains the global quit (130) and is labelled as quit. Rationale: `[C]` implied `Ctrl+C`, which exits; `Y` is the mnemonic for yank and matches the existing alias.
- **D73** — The translator shows a permanent two-row footer with its complete key set. Rationale: discoverability cannot depend on a modifier or a hidden help screen; two rows fit at 80×24.
- **D74** — A software block cursor blinks at 500 ms: placeholder when empty, end of text when not, hidden with the language list. Rationale: the terminal cursor is hidden globally; a software marker avoids changing terminal state on every modal.
- **D75** — One opaque palette for every overlapping surface: `Rgb(35, 43, 54)` / `Rgb(220, 227, 236)` / `Rgb(76, 90, 110)`; diff tints adjusted. Rationale: a single surface separates overlays from the home screen and prevents per-modal drift.
- **D76** — Balanced liveness: tree on events under the repository root plus a 5 s poll; git status/log on events plus a 2 s poll; coalesced; failure keeps the last good data. Rationale: no restart, without a 1 s walk of a 50k-file tree.
- **D77** — Refreshes continue while an overlay is open. Rationale: closing a modal should reveal current data; coalescing bounds the cost.
- **D78** — A tree refresh preserves collapsed directories, selection by path (or nearest), and offset. Rationale: a refresh that moves the user's place is worse than a stale pane.
- **D79** — `● M` (yellow) / `● N` (green) until the row is selected or opened; the `HH:MM` column from Round 3 Q5 is dropped. Rationale: the marker is the requested information; the time column costs the width the wrap needs.
- **D80** — `[2]` shows the path relative to the watched root, wrapped to at most 3 lines, cursor on line 1, continuations aligned, `…` on line 3 if needed; the full path stays in the diff title. Rationale: the absolute prefix wastes the width and the complete name remains reachable.
- **D81** — Relative watched paths resolve against the repository root (start directory outside a repo), with `~` expansion, in `--watch`, `watch_root`, and `[A]`; config accepts relative. Rationale: one anchor, matching Round 3 Q5.
- **D82** — A contextual shortcut pane in the third column below Git log, at the height of Tools and the system monitor, two columns at 120×40 and one at 80×24. Rationale: discoverability without a new key or surface.
- **D83** — The shortcut pane follows the active surface: focused home pane normally, diff/translator/language list while one owns the keyboard. Rationale: a guide must describe what the keyboard will actually do.

### Changes applied to `SPEC.md`

- Header: **Status: draft — revision 3, awaiting approval**; last updated 2026-12-07.
- §1/§3: liveness and in-app discoverability recorded as product goals.
- §4: no full-screen help browser or tutorial.
- §5: `[2]` gains markers, relative paths, and 3-line wrapping; tree/git become live; new **Shortcut guide** row; diff/translator/language list gain the opaque surface; translator gains `[Y]`, `[Enter]`, and the footer; configurable key bindings added to *Later*.
- §6: **R27–R37**.
- §7: **Liveness**, **Refresh safety**, **Modal surface**, **Cursor animation**, **Watched rendering**, **Path resolution**, **Discoverability**; scale now states refreshes run on the worker; rendering now states the third column keeps three blocks at 80×24.
- §8: **AC-32–AC-44**.
- §9: liveness, modal palette, and README-parity constraints.
- §10: **D72–D83**.
- §11: eight new risks (polling cost, background refresh moving the cursor, light themes, cursor CPU, guide drift, breaking copy key, wrap scroll math, CLI path base).
- §12: **O10–O19** closed; no open questions.
- §13: revision 3 row.

### Deferred

- A full-screen, searchable keyboard-help overlay — the contextual pane covers the need without a new surface.
- Configurable key bindings — fixed for now; recorded in *Later*.
- A theme-derived modal tint — the fixed palette is the contract until a light-theme complaint exists.
- Persisting the watched-change markers across restarts — Robin still keeps no session state (D36).
- Restoring the `HH:MM` column — superseded by D79; revisit only if the marker alone proves insufficient.

### Open questions

None. O10–O19 are closed; revision 3 awaits only the approval of this document.

### Process notes

- Files written this round: `docs/spec/SPEC.md`, `docs/spec/Kickoff.md`. No code, test, configuration, or other documentation was modified.
- Round 3 Q5 is now partly superseded: the relative path and the change marker are restored; the `HH:MM` column is dropped with a recorded reason (D79).
- The copy-key change is a breaking key-map change; the implementation must update the README key map in the same commit (AC-44) and mention `Ctrl+C` as quit in the release notes.
- The repository's documentation rules keep `docs/spec` in English; the user conversation remains in Portuguese.

---

## Round 12 — Approval

**Date:** 2026-12-07
**User:** "Aprovo"

Revision 3 is approved as written. `docs/spec/SPEC.md` is now:

```text
**Status:** approved
**Approved:** 2026-12-07 (revision 3; revision 2 on 2026-12-02; revision 1 on 2026-12-01)
```

No requirement, decision, or acceptance criterion changed between the draft and the approval. O10–O19 remain closed; there are no open questions.

**Handoff conditions for implementation:**

- `docs/spec/SPEC.md` is the source of truth for scope and acceptance; this log explains the reasoning.
- The README key map must change in the same commit as the key change: `[Y] Copy all`, `[Enter] Translate`, `Ctrl+C` quit (AC-44).
- Tests and any contract change need explicit approval before being modified; existing tests must keep passing.
- No file outside `docs/spec/` was modified during the kickoff.

---

## Round 13 — Revision 4 (translator labels and chords)

**Date:** 2026-12-08
**User:** "Na tela do tradutor, existe [1] Original e [2] Destino (ou algo assim). Isso dá a falsa impressão de que dá pra navegar de um lado pro outro. Remova os números. Aliás, os atalhos como [S] ou [T] devem passar a ser uma combinação com alt, porque ao tentar iniciar uma frase pra traduzir com S ou T, ativa o atalho e não deixa escrever, indo pra tela de selecionar linguagem."
**Approval:** "Aprovo as 9 edições (Recomendado)" — 2026-12-08, covering the nine existing tests listed below.

### What the report showed

- The modal headers `[1] - Original` and `[2] - Result` reuse the home pane numbers, so the two panels look like `[1]`/`[2]` navigation that does not exist.
- `V`, `Y`, `S`, and `T` acted as commands while the input was empty, so a sentence starting with `S` or `T` opened the language list instead of typing the first letter.

### Decisions

- **D84** — Every translator action is a chord (`Alt+S`, `Alt+T`, `Alt+V`, `Alt+Y`, plus `Ctrl+Y`); plain letters always type. Supersedes the empty-input rule of D56/D72.
- **D85** — The panels are `Original` and `Result` with no digit prefix; the language rows show `Source: …` / `Target: …` with no key hint. The permanent footer carries the keys.

### Why `V` and `Y` moved too

The same failure applies to `V` ("Vou…") and `Y` ("Yesterday…"), and a mixed rule ("plain `v` pastes only when empty") would keep two meanings for one key. One rule is easier to learn and to test.

### Why the language rows lost their hint

`[Alt+T] Target: Portuguese (Brazilian)` is 39 cells; the result panel holds 35 at 80×24, so the language name would clip. The footer already lists `Alt+S source` and `Alt+T target` on its second row, so nothing is lost.

### Approved test edits (nine)

| # | Test | Change |
| --- | --- | --- |
| 1 | `app::should_paste_when_the_plain_v_key_is_pressed_on_an_empty_input` | now asserts plain `v` types |
| 2 | `app::should_open_the_target_list_when_the_plain_t_key_is_pressed` | now asserts plain `t` types |
| 3 | `app::should_copy_when_y_is_pressed_on_an_empty_input` | now asserts plain `y` types |
| 4 | `app::should_type_a_plain_v_when_the_input_already_has_text` | renamed `should_append_a_plain_v_to_the_input` |
| 5 | `app::should_type_y_when_the_input_already_has_text` | renamed `should_append_a_plain_y_to_the_input` |
| 6 | `ui::should_keep_the_result_labels_visible_while_the_list_is_open` | asserts `Result` and `Target:` |
| 7 | `ui::should_show_the_full_translator_footer_when_the_modal_is_narrow` | asserts the four `Alt+` hints |
| 8 | `ui::should_label_copy_as_y_in_the_result_panel` | renamed; asserts `[Alt+Y] Copy all` |
| 9 | `shortcuts::should_list_the_copy_key_as_y_when_describing_the_translator` | renamed; asserts `Alt+Y` |

New tests (no approval required): plain `v`, `t`, `s`, and `y` type on an empty input; the headers carry no `[1]`/`[2]` prefix.

### Changes applied to `SPEC.md`

- Header: revision 4 approved 2026-12-08.
- §3/§7: panel names and footer hints.
- §6: R10/R18 chords.
- §8: AC-9/23/26/29/32/44 reworded; **AC-45** and **AC-46** added.
- §10: D12/D34/D56/D64/D68/D72 aligned; **D84** and **D85** added.
- §11: chord-width risk.
- §12: **O20/O21** closed; §13: revision 4 row.

### Handoff conditions

- The README key map and the two feature bullets change in the same commit (AC-44).
- The three `app` behaviour tests and the three label tests change only with the `Approved-by` line recorded here.
- `LC_ALL=C LANG=C scripts/check.sh` must pass before the commit.
- The next release is `0.2.0`; the migration note lists the three breaking changes: removal of `Alt+C`, plain letters becoming text, and relative `--watch` resolution.
