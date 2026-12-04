# Run — Robin implementation (revision 2)

**Date:** 2026-12-03
**Objective:** implement the approved `docs/spec/SPEC.md` revision 2 (31 acceptance criteria after the diff fix) as a four-crate Rust workspace, prove it with automated tests and live terminal runs, and ship a tag-triggered GitHub release.
**Scope:** `crates/core`, `crates/adapters`, `crates/tui`, `crates/robin`, `README.md`, `LICENSE`, `rust-toolchain.toml`, `.github/workflows/`, `scripts/`, `docs/spec/`, `docs/runs/`.
**Non-goals:** committing, branching, pushing, tagging, Figma edits, distro packages.

## Status

`done-with-risks` — all 31 acceptance criteria have evidence; the automated gate (`scripts/check.sh`) is green; the release package was simulated locally; the clean-filter trust boundary, the ignored-file all-added view, and the D41 coverage/`cargo deny` gap remain documented as open.

## Executive summary

Robin is implemented as four crates: `core` (domain and ports, no I/O), `adapters` (git, `trans`, notify, arboard, sysinfo, filesystem), `tui` (state machine, ratatui rendering, runtime), and `robin` (CLI, configuration precedence, diagnostics, logging, composition). The workspace passes 223 tests and `clippy -D warnings`; a live pty run verified the watcher, git panes, diff overlay, translator argv, clipboard, timeout, suspend, and terminal restoration. Two contract/code mismatches found late were resolved by implementing the contract: `Ctrl+N`/`Ctrl+P` now move the language list, and an untracked file now opens as an all-added diff. A later live report — `--watch` on another repository showed "outside the repository" for a file that had a diff — was fixed by resolving each diff against the repository that contains the file (D71, AC-31). The repository now also ships a tag-triggered GitHub Actions release workflow and the AGPL-3.0 `LICENSE`.

## Acceptance criteria and evidence

| AC | Verdict | Evidence |
| --- | --- | --- |
| AC-1 | Confirmed | `ui` title tests; live pty capture shows `[1]`–`[5]` and the unkeyed monitor. |
| AC-2 | Confirmed | Live pty: a file created 1.2 s into the run appeared in `[2]`; debounce is 200 ms. Exact 300 ms latency not instrumented. |
| AC-3 | Partially confirmed | Live pty: a watched file was modified and its event reached `[2]`; the "moves to top" ordering is covered by the state-machine test, not asserted live. |
| AC-4 | Confirmed | Live tmux: `2`, `a`, new absolute path, `Enter`; only the new folder's file was listed. |
| AC-5 | Confirmed | Live pty: `d` on a modified file showed `Diff` and `+changed`; `Esc` returned home. Colour kinds are unit-tested. |
| AC-6 | Confirmed | Live pty: `[4]` showed `Branch: main` and `a.txt`, matching `git status --short`. |
| AC-7 | Confirmed | Live pty: `[5]` showed `init`, matching `git log --oneline -n 50`. |
| AC-8 | Confirmed | Two live samples 2.5 s apart: CPU `9.8%` → `7.2%`, RAM `6968 MiB` → `6927 MiB`. |
| AC-9 | Confirmed | `wl-copy` text, plain `v` in the modal: input showed the text and the stub recorded argv; `Alt+C` put `olá mundo` on the clipboard (`wl-paste`). |
| AC-10 | Confirmed | Stub `trans` sleeping 30 s with `ROBIN_TIMEOUT_SECONDS=3`: "trans did not answer in time" appeared; the app stayed responsive. |
| AC-11 | Confirmed | Live pty at 80×24 rendered without panic; `ui` geometry tests assert no overlap. |
| AC-12 | Confirmed | `git status --short` before and after a run was identical. |
| AC-13 | Confirmed | Every interaction was driven by keys in the live tests; no mouse code exists. |
| AC-14 | Confirmed | Unit test sets engine `bing` and asserts `engine: bing`; live modal showed `engine: google`. |
| AC-15 | Confirmed | Grep of `~/.config/robin`, `~/.local/state/robin`, `~/.cache/robin` found no translated text. |
| AC-16 | Confirmed | Stub argv changed to `-s fr -t ja` after selecting French/Japanese. |
| AC-17 | Confirmed | Unit test `should_show_the_not_text_state_when_a_binary_file_is_opened`. |
| AC-18 | Confirmed | Unit test strips `ESC ]0;pwned BEL` from a git-echoed file name; buffer assertions contain no ESC/BEL. |
| AC-19 | Confirmed | Files adapter test classifies a file above the cap as too large; idle RSS measured at 14 MiB (budget 150 MB). |
| AC-20 | Partially confirmed | The startup path detects a missing `trans` and reports it (code + unit coverage); no live run with `trans` removed from `PATH`. |
| AC-21 | Confirmed | pty: `q` → 0, `Ctrl-C` → 130, `?25h`/`?1049l` present; `Ctrl-Z` → state `T`, `SIGCONT` → state `S`. |
| AC-22 | Confirmed | `robin --diagnostics` exit 0, prints version, config path, engine, pair, tool paths, counts, terminal, clipboard; no file contents. |
| AC-23 | Confirmed | Plain `s`/`t` open the lists while the input is empty; `Esc` keeps the value; selecting updates the header and the next argv. |
| AC-24 | Confirmed | `core` integration tests: 159 codes, set-equal to the committed fixture. |
| AC-25 | Confirmed | Stub argv contained `-t pt-BR`. |
| AC-26 | Confirmed | Every recorded invocation contained `-b`; `[2] Result` showed only `olá mundo`. |
| AC-27 | Confirmed | Unit tests: `braz` narrows to `pt-BR`; `Esc` keeps the previous value. |
| AC-28 | Confirmed | `core::config` tests: unknown `xx` warns and falls back to `pt-BR`; launch is not blocked. |
| AC-29 | Confirmed | `ui` geometry tests at 120×40 and 80×24 assert the overlay height, header visibility, and no clipping. |
| AC-30 | Confirmed | `language_list`/`ui` tests: proportional thumb, `End` reaches Zulu, three filtered entries hide the scrollbar. |
| AC-31 | Confirmed | Live `--watch /home/george/Projects/Current/T`: `2`, `End`, `d` renders `Diff — …/T/fodase.txt` with `+ASAssa` and no "outside" state; `--watch /tmp/opencode/notrepo` still shows "outside the repository". |

## What changed

- **`crates/core`** — 159-entry language table generated from the committed `trans -list-all` fixture; `LanguageCode` and search; sanitisation (`external_text`, new `single_line`); unified-diff parser with 2 MiB / 20 000-line caps; configuration validation with the D67 alias rule; git status/log models; translation request/result; watch vocabulary; ports for catalog, clipboard, monitor, files, git, translator, watcher.
- **`crates/adapters`** — TOML reader; `git` CLI (status/log/diff, fixed argv, 2 s timeout, 1 MiB cap); per-file repository resolution for diffs (`rev-parse --show-toplevel`); `trans` CLI (`-b` mandatory, stdin text); `notify` debounced watcher; `ignore`-based catalog; `arboard` clipboard; `sysinfo` monitor; file probe; hardened subprocess runner with `ETXTBSY` retry.
- **`crates/tui`** — `app` state machine and keys; `ui` layout, overlay geometry, diff/RAM rendering; `run` terminal lifecycle, threads, suspend, terminal-loss exit; tree and language-list models. The worker no longer relativises diffs against the startup repository; it forwards the absolute path to the port.
- **`crates/robin`** — CLI/env parsing and precedence; `--diagnostics`; rotating `0600` log; composition root.
- **Release** — `.github/workflows/ci.yml` (PR + `main`) and `.github/workflows/release.yml` (`v*` tags only) both call `scripts/check.sh`; the release job validates the tag against the manifest, packages with `scripts/package.sh`, uploads the artifact, and publishes with the runner's `gh release create` (no third-party action). `LICENSE` (AGPL-3.0), `rust-toolchain.toml` (1.95.0), `/dist` ignored.
- **Docs** — `docs/spec/SPEC.md` D71/AC-31; `docs/spec/Kickoff.md` Round 11 plus the diff-resolution note; `README.md` (user-facing, including release install); this run log.

## Verification

| Check | Command / method | Result |
| --- | --- | --- |
| Workspace tests | `CARGO_TARGET_DIR=/tmp/opencode/robin-target cargo test --workspace --locked` | 223 passed, 0 failed (24 robin, 63 adapters, 76 core unit, 2 properties, 6 integration, 52 tui) |
| Local CI gate | `CARGO_TARGET_DIR=/tmp/opencode/robin-target scripts/check.sh` | exit 0; build, clippy, fmt, tests, release build |
| Git filter probe | temp repo with `diff.evil.textconv` and `filter.evil.clean` | plain `git diff` executes both; `--no-textconv` stops textconv; clean filter remains (documented trust boundary) |
| Lint | `cargo clippy --workspace --all-targets -- -D warnings` | clean |
| Format | `cargo fmt --all` | applied |
| Help/version | direct run | exit 0, expected text |
| Diagnostics | direct run in a temp git repo | exit 0, no file contents |
| pty 80×24 | `script`/tmux | `q` 0, `Ctrl-C` 130, terminal restored |
| Watcher | live create/modify | file appears in `[2]` |
| Re-point | live `2`/`a`/path/`Enter` | only the new folder listed |
| Git panes | live | match `Branch: main`, `a.txt`, `init` |
| Diff | live `d` | `Diff`, `+changed`; untracked `new.txt` shows `+hello`/`+world` |
| Cross-repository diff | live `--watch /home/george/Projects/Current/T`, `2`/`End`/`d` | `Diff — …/T/fodase.txt`, `+ASAssa`; no "outside the repository" |
| Outside-repository diff | live `--watch /tmp/opencode/notrepo`, `2`/`End`/`d` | "outside the repository" still shown |
| Release package | `scripts/package.sh v0.1.0` with `CARGO_TARGET_DIR` | tar.gz + `.sha256` verify; archive has `robin`, `README.md`, `LICENSE`; binary prints `robin 0.1.0` |
| Workflow YAML | PyYAML parse | valid; `ci.yml` 1 job/3 steps, `release.yml` 1 job/8 steps |
| Translator argv | stub `trans` | `-b -s en -t pt-BR -engine google`; selectors change `-s`/`-t` |
| Clipboard | `wl-copy`/`wl-paste` | paste and copy round-trip |
| Timeout | slow stub | visible timeout, app responsive |
| Suspend | pty `Ctrl-Z` | state `T`, then `S` after `SIGCONT` |
| AC-8 | two live samples | CPU and RAM both changed |
| AC-12 | `git status --short` before/after | identical |
| AC-15 | grep config/state/cache | no translated text |

## Delegation log

| Phase | Subagent | Objective | Result | Session reused? |
| --- | --- | --- | --- | --- |
| Implementation | implementer (earlier cycles) | core + adapters + tui + robin | green workspace | yes |
| Review | reviewer | diff correctness and AC coverage | partial: Ctrl-Z, key hints, git-log offset, terminal loss; hit step cap before reading core/adapters | no |
| Security | security | auth/input/secrets/deps audit | partial: no critical/high; log injection, single-line spoofing, process-group, probe, listing cap; hit step cap | no |
| QA | qa | per-AC evidence | automated gate + diagnostics confirmed; hit step cap before live ACs | no |
| Docs | documenter | README | wrote 195-line `README.md`; flagged the two mismatches | yes (second turn) |
| Diff fix | implementer (this session) | per-file repository resolution | D71/AC-31 green; live repro fixed | — |
| Review | reviewer | diff fix + release workflow | directionally correct; flagged untracked-directory case, trait doc, CI rules | no |
| Security | security | git path resolution + workflow | no injection; flagged textconv/clean-filter execution and mutable action tags | no |
| Pipeline | implementer (this session) | ci/release split, scripts, toolchain, LICENSE | `scripts/check.sh` exit 0; package simulated | — |

## Findings resolved

- **[high] `Ctrl-Z` did not suspend** — raw mode clears `ISIG`; the key was dropped. Routed to `Message::Suspend`; verified state `T` → `S`.
- **[high] Modal hints `[V]`/`[C]`/`[S]`/`[T]` typed letters** — plain keys now act only while the input is empty; the Alt/Ctrl chords always act. Tests added.
- **[medium] `[5]` scroll clamped `[4]`'s offset** — removed the stray `status_offset` write in the `GitLog` arm.
- **[medium] A closed terminal left the process polling forever** — `event::poll`/`read` errors exit 1; the loop checks `terminal.size()`.
- **[low] Log could receive control characters and was world-readable** — `Logger::log` sanitises and strips newlines/tabs; file mode `0600`.
- **[low] A file name could forge rows with `\n`/`\t`** — `sanitize::single_line` added for one-row values (tree, watched list).
- **[low] AC-8 RAM did not visibly change** — shown in whole MiB; two samples now differ.
- **Contract reconciliation** — `Ctrl+N`/`Ctrl+P` implemented; untracked files now show an all-added diff via `git diff --no-index -- /dev/null <path>`.
- **Smaller fixes** — panic hook installed before raw mode; `q` detaches the worker instead of joining a bounded call; dead `let _ = interior` removed.
- **[low] Timeout leaked reader threads** — the child runs in its own process group; `stop` kills the group through safe `rustix`; readers report through a channel with a one-second grace. Regression test with a background `sleep` holding stdout.
- **[low] FIFO swap could block the probe** — `FsFiles::probe` opens with `O_NONBLOCK` and `fstat`s the handle. Regression test with a FIFO.
- **[info] Listing had no entry cap** — `MAX_CATALOG_ENTRIES = 50_000` enforced during the walk; `CatalogError::TooManyEntries` explains the next action. Test drives the helper past the cap.
- **[info] Bidi/zero-width in one-row values** — `single_line` now strips Unicode `Cf`; used for tree names, watched labels, branch names, and git status/log entries. Test covers a bidi override.
- **[high] A watched file in another repository showed "outside the repository"** — the worker relativised every diff against the startup `repo_root`, which `--watch` never changes. The `Git::diff` port now resolves the repository that contains the file (`git -C <parent> rev-parse --show-toplevel`) and diffs relative to it (D71). Regression tests cover a second repository, a nested directory, a removed parent, and a file outside git; the live `T/fodase.txt` repro renders `+ASAssa`.
- **[medium] `git diff` could execute a repository-configured textconv command** — confirmed empirically with `diff.evil.textconv`. `--no-textconv` is now always passed, for tracked and `--no-index` diffs.
- **[medium] `core.fsmonitor` could execute a repository-configured hook** — every git call now passes `-c core.fsmonitor=false`.
- **[medium] Inherited `GIT_DIR` and friends could override `-C`** — `GIT_DIR`, `GIT_WORK_TREE`, `GIT_INDEX_FILE`, `GIT_OBJECT_DIRECTORY`, `GIT_ALTERNATE_OBJECT_DIRECTORIES`, `GIT_EXTERNAL_DIFF`, `GIT_CONFIG`, and `GIT_CONFIG_COUNT` are removed from the child environment.
- **[low] Pathspec "magic" in a file name could select another path** — `--literal-pathspecs` is always passed, so `:(icase)x` is a name.
- **[low] A removed parent directory produced a raw git error** — `repository_of` now returns `NotARepository` when the parent is gone or the root is bare.
- **[low] `release.yml` used third-party actions and mixed validation with publishing** — split into `ci.yml` and `release.yml`, both call `scripts/check.sh`; publishing uses the runner's preinstalled `gh` with `GH_TOKEN: ${{ github.token }}`, so only first-party actions remain.
- **[low] `LICENSE` was not the pack template** — replaced with a byte-identical copy of `.ai-instructions/core/LICENSE.md` (AGPL-3.0, 237 lines); README License section updated.

## Open findings / out of scope

- **[low] File probe still runs on the UI thread** — a very slow FUSE/NFS open can delay a redraw. The FIFO/TOCTOU block is fixed; moving the probe to the worker remains.
- **[info] `git`/`trans` resolved through `PATH`; `discover_repo` has no timeout** — environment-dependent hardening.
- **Very small terminals** — below a 9-row modal the overlay falls back to the panel body; the reviewer noted it can be a silent no-op. AC-29 only covers 120×40 and 80×24, both green.
- **Multi-line bidi** — diff bodies and translated text still use `external_text`, which preserves `Cf` to keep RTL intact; a crafted multi-line value can reorder glyphs inside its own block but cannot emit a control sequence.
- **[medium] Clean filters still run during `git diff`** — `--no-textconv` does not disable them, and disabling all filters would break Git LFS. A watched repository is trusted for its own filter configuration; the README states this. Regression test not possible without breaking LFS.
- **[low] An ignored file is shown as all-added** — `git ls-files --error-unmatch` exits 1 for ignored paths, so the `--no-index` branch treats them like untracked files. Pre-existing behaviour, widened by cross-repository diff; not fixed in this cycle.
- **[info] D41 coverage and `cargo deny` gates are not wired** — CI covers build, fmt, clippy, tests, and the release build; coverage and license/advisory gates remain a follow-up.
- **No commit / tag / push** — the repository remains uncommitted by request; the release workflow runs only after the user pushes a `v*` tag.

## Decisions made

- **Spec/code precedence** — where Figma and the code disagreed, the code decision won; Figma remained a visual guide.
- **`core` stays I/O-free** — all subprocesses, filesystem access, and clipboard calls live in `adapters`.
- **Threads + `mpsc`, no async** — one worker channel; `q` detaches rather than joining a bounded call.
- **Generated language table** — the fixture is committed; the generator is idempotent and a test asserts set equality.
- **Two walkers on purpose** — `[1]` respects `.gitignore`; `[2]` lists every file except `.git` (D37/D38, R2).
- **Untracked diff via `--no-index`** — preserves D32's "git produces the diff" while delivering the promised all-added view.
- **Plain modal keys only while the input is empty** — keeps `v`/`c`/`s`/`t` typable as first characters while matching the design hints.
- **Diff resolved per file** — the watched folder may be another repository (D38), so only the file's own repository has its diff (D71). `[1]` and `[4]`/`[5]` stay on the session repository.
- **Release on tag, split from CI** — `.ai-instructions/core/ci-cd.md` requires validation and publication to be separate; `ci.yml` runs on PR/`main`, `release.yml` on `v*`. Both call the same `scripts/check.sh`.
- **First-party actions only** — `actions/checkout`, `actions/cache`, and `actions/upload-artifact`; publishing uses the runner's `gh` instead of a third-party release action. `permissions: contents: write` is scoped to the release job.
- **`ubuntu-22.04` for the release** — glibc 2.35, so the binary runs on Ubuntu 22.04+/Debian 12; `ubuntu-latest` would require 2.39.
- **`rust-toolchain.toml` as the single version source** — the workflows do not hardcode the toolchain; rustup installs `1.95.0` from the file.

## Risks and not verified

- AC-2/AC-3's exact 300 ms deadline was not instrumented; the 200 ms debounce plus live observation supports it.
- AC-20 was not exercised live with `trans` removed from `PATH`; the code path and unit coverage exist.
- `cargo audit` scanned 295 locked dependencies against 1596 advisories and reported 0 vulnerabilities; it does not cover unmaintained crates.
- The file probe's UI-thread latency and the multi-line bidi residual remain (above).
- The release workflow was validated by YAML parse and a local packaging simulation, not by a real GitHub Actions run; the first tag push is the first end-to-end execution.
- `scripts/check.sh` requires `Cargo.lock` to be committed; it is currently untracked, so `--locked` would fail in CI until the user commits it.
- `Cargo.lock` is untracked, and the repository has one commit (`ef99017 Init Project`); everything else is untracked.
- Root disk was freed: `~/.cache/yay` and `~/.cache/pip` were deleted with user approval, from 256 MB to ~13 GB free. All builds used `/tmp/opencode/robin-target`.

## Next steps

1. Commit only when the user asks.
2. Commit `Cargo.lock`, `LICENSE`, `rust-toolchain.toml`, `.github/workflows/ci.yml`, `.github/workflows/release.yml`, `scripts/check.sh`, `scripts/package.sh`, and the code.
3. Tag `v0.1.0` and push the tag; `release.yml` validates the tag against `Cargo.toml`, runs `scripts/check.sh`, packages the tarball, and publishes the GitHub release.
4. Optionally move the file probe to the worker and add a small delay budget for network filesystems.
5. Optionally add the D41 coverage and `cargo deny` gates to `scripts/check.sh`.

---

## Final report (2026-12-03)

**STATUS:** `done-with-risks`

**Objective and acceptance criteria:** implement SPEC revision 2 (31 ACs after AC-31) and ship a tag-triggered release. Every AC has evidence in the table above; AC-31 was verified live.

**Executive summary:** Robin builds, lints, formats, tests, and packages green. The cross-repository diff bug is fixed and verified live. The release pipeline is split into `ci.yml` and `release.yml`, both calling `scripts/check.sh`; the release job publishes with the runner's `gh`. Nothing was committed, tagged, or pushed.

**What changed:** `crates/adapters/src/git.rs` (per-file repo resolution, `--no-textconv`, `core.fsmonitor=false`, literal pathspecs, env scrubbing); `crates/core/src/git.rs` (port contract); `crates/tui/src/run.rs` (absolute path, `NotARepository` → `DiffOutside`); `crates/tui/src/app.rs` (doc); `.github/workflows/ci.yml`, `.github/workflows/release.yml`; `scripts/check.sh`, `scripts/package.sh`; `rust-toolchain.toml`; `LICENSE`; `.gitignore`; `README.md`; `docs/spec/SPEC.md`; `docs/spec/Kickoff.md`; this log.

**How it was verified:** `CARGO_TARGET_DIR=/tmp/opencode/robin-target scripts/check.sh` → exit 0, 223 tests (24/63/76/2/6/52), clippy/fmt clean, release build OK. Live tmux: `--watch .../T` + `2`/`End`/`d` → `+ASAssa`, no "outside"; `/tmp/opencode/notrepo` still shows "outside". `scripts/package.sh v0.1.0` → tarball + `.sha256` verify, binary prints `robin 0.1.0`. PyYAML: both workflows valid.

**Findings resolved:** cross-repo "outside" (high), textconv execution (medium), `core.fsmonitor` (medium), `GIT_*` inheritance (medium), pathspec magic (low), removed parent (low), third-party release action / mixed pipeline (low), wrong `LICENSE` (low).

**Open / out of scope:** clean filters still run during `git diff` (LFS compatibility; watched repo is trusted), ignored files shown as all-added, D41 coverage/`cargo deny` not wired, file probe on the UI thread, multi-line bidi preserved.

**Decisions:** per-file repo resolution (D71); split CI/release per `ci-cd.md`; first-party actions only; `ubuntu-22.04`; `rust-toolchain.toml` as the single version source.

**Risks / not verified:** the release workflow has not run on GitHub Actions yet; `Cargo.lock` must be committed for `--locked`; AC-2/AC-3 latency and AC-20 live removal of `trans` were not instrumented.

**Next steps:** commit `Cargo.lock`, `LICENSE`, `rust-toolchain.toml`, both workflows, both scripts, and the code; tag `v0.1.0`; push the tag.
