English | [Português](docs/human_guide/pt-BR/README.md)

# Robin

Robin is a keyboard-first terminal workbench for a Linux repository: a file tree, a live list of files under a watched folder, read-only git status and log panes, a CPU/GPU/RAM monitor, a working-tree diff overlay, and a translator modal — all in one terminal window, without leaving the keyboard. It is a Rust 2024-edition workspace of four crates.

## Documentation

- [Full guide](docs/human_guide/en/README.md)
- [Installation](docs/human_guide/en/installation.md)
- [Usage](docs/human_guide/en/usage.md)
- [Design decisions](docs/design/DESIGN.md)

## Features

- Seven home blocks: `[1]` repository tree, `[2]` watched files, `[3]` tools, an unkeyed system monitor, `[4]` git status, `[5]` git log, and a contextual shortcut guide below `[5]`.
- `[2]` lists every file under a watched root and updates as files are created, changed, or removed; `a` re-points the root at runtime. A changed file carries `● M` (modified, yellow) or `● N` (created, green) until its row is selected or opened, and its path is shown relative to the root, wrapped to at most three lines.
- `[1]`, `[4]`, and `[5]` stay live: file events refresh them within a second, and a short poll (5 s for the tree, 2 s for git) covers anything the watcher misses. The tree keeps its collapsed folders and selection across refreshes.
- The shortcut guide follows the active surface — the focused pane, or the overlay that owns the keyboard — and lists that surface's keys in two columns at 120×40 and one at 80×24.
- A diff overlay (`d` or `Enter`) renders the working-tree diff for the selected file, resolved against the repository that contains it — so `--watch` on another repository still shows that repository's diff.
- A translator modal with independent source (`Alt+S`) and target (`Alt+T`) selectors over 159 languages, paste, translate, and copy. Its bottom rows always list the bound keys, and the input shows a blinking cursor.
- Every overlay (translator, language list, folder prompt, diff) shares one opaque bluish-gray surface, so the screen behind it never shows through.
- Git is optional: without a repository the git panes degrade with a message instead of failing.

## Requirements

- Linux with X11 or Wayland.
- A modern truecolor terminal. Layout is correct at 120×40 and usable at 80×24; tmux is supported.
- `git` is optional.
- Translation needs `translate-shell` (`trans`) and `gawk` on `PATH`; `trans` itself requires `bash` or `zsh`. Robin detects missing tools at startup and reports them instead of crashing; every other pane keeps working.

## Build and install

```sh
cargo build --release
cargo install --path crates/robin
```

The binary is `robin`; the version comes from `Cargo.toml`.

### From a release

Each `v*` tag publishes `robin-<tag>-x86_64-unknown-linux-gnu.tar.gz` and its
`.sha256` on the GitHub releases page. The archive contains the binary,
`README.md`, and `LICENSE`.

```sh
curl -LO https://github.com/georgejrdev/Robin/releases/download/v0.2.0/robin-v0.2.0-x86_64-unknown-linux-gnu.tar.gz
curl -LO https://github.com/georgejrdev/Robin/releases/download/v0.2.0/robin-v0.2.0-x86_64-unknown-linux-gnu.tar.gz.sha256
sha256sum -c robin-v0.2.0-x86_64-unknown-linux-gnu.tar.gz.sha256
tar -xzf robin-v0.2.0-x86_64-unknown-linux-gnu.tar.gz
install -Dm755 robin-v0.2.0-x86_64-unknown-linux-gnu/robin ~/.local/bin/robin
```

The release binary is built on Ubuntu 22.04 (glibc 2.35), so it runs on
Ubuntu 22.04+ and Debian 12+. A build on a newer distribution may require a
newer glibc.

## Usage

```sh
robin [PATH] [OPTIONS]
```

The shortest start, from inside the repository:

```sh
robin .
```

| Option | Meaning |
| --- | --- |
| `PATH` | Start directory (default: current directory) |
| `--config <FILE>` | Read configuration from `FILE` |
| `--watch <DIR>` | Watch `DIR` instead of the repository root; absolute, `~/...`, or relative to the repository root |
| `--engine <NAME>` | Override the translation engine |
| `--diagnostics` | Print environment facts and exit |
| `-h`, `--help` | Print help and exit |
| `-V`, `--version` | Print the version and exit |

`PATH` must exist and be a directory; otherwise Robin exits with status 1.

`--watch` and `watch_root` accept an absolute path, a `~/` path, or a path relative to the repository root; `~` alone means the home directory. The resolved absolute path is what `--diagnostics` prints.

## Keys

### Home

| Key | Action |
| --- | --- |
| `q` | Quit (exit 0) |
| `1`–`5` | Focus the numbered pane |
| `Tab` / `Shift-Tab` | Cycle focus |
| `j` / `k`, `Up` / `Down` | Move the selection |
| `a` | Pane action: re-point `[2]`, open the translator from `[3]` |
| `d` or `Enter` | Open the diff overlay for the selected file |
| `Left` / `Right` | Collapse / expand a tree directory |
| `Home` / `End`, `PageUp` / `PageDown` | Jump and page |
| `Ctrl-C` | Quit (exit 130) |
| `Ctrl-Z` | Suspend; `SIGCONT` resumes |

The guide below `[5]` lists the keys bound to the surface that currently owns the keyboard.

### Translator

| Key | Action |
| --- | --- |
| `Enter` | Translate |
| `Esc` | Close the modal |
| `Alt+V` / `Ctrl+V` | Paste and translate |
| `Alt+Y` / `Ctrl+Y` | Copy the result |
| `Alt+S` | Source language list |
| `Alt+T` | Target language list |
| `Ctrl+U` | Clear the input |
| `Ctrl-C` | Quit (exit 130) |

Every action is a chord: plain `v`, `y`, `s`, and `t` always type, because a sentence can start with any of them. `Ctrl-C` always quits, so use `Alt+Y` or `Ctrl+Y` to copy. There is no `Alt+C`: the old copy chord is gone. The modal's last two rows repeat these keys, and the cursor blinks at the end of the input.

### Language list

| Key | Action |
| --- | --- |
| `Up` / `Down`, `PageUp` / `PageDown`, `Home` / `End` | Move the selection |
| `Ctrl+J` / `Ctrl+K`, `Ctrl+N` / `Ctrl+P` | Move down / up |
| Printable characters | Filter (plain `j` / `k` type into the filter) |
| `Backspace` / `Delete` | Edit / clear the filter |
| `Enter` | Select |
| `Esc` | Cancel and keep the previous value |

## Configuration

Read once at startup from `$XDG_CONFIG_HOME/robin/config.toml`, falling back to `$HOME/.config/robin/config.toml`. The file is optional.

```toml
version = 1
engine = "google"
source_language = "en"
target_language = "pt-BR"
watch_root = "/absolute/path"
timeout_seconds = 10
```

| Key | Default | Notes |
| --- | --- | --- |
| `version` | `1` | A different value warns |
| `engine` | `"google"` | Passed to `trans -engine` |
| `source_language` | `"en"` | Code from the embedded table |
| `target_language` | `"pt-BR"` | Code from the embedded table |
| `watch_root` | repository root | Absolute, `~/...`, or relative to the repository root |
| `timeout_seconds` | `10` | Whole seconds, 1–600 |

Precedence is CLI > environment > file > default. Unknown keys, unknown language codes, and invalid values warn and fall back; they never stop launch.

## Environment variables

| Variable | Meaning |
| --- | --- |
| `ROBIN_ENGINE` | Translation engine |
| `ROBIN_SOURCE_LANGUAGE` | Source language code |
| `ROBIN_TARGET_LANGUAGE` | Target language code |
| `ROBIN_WATCH_ROOT` | Watched root (absolute, `~/...`, or relative to the repository root) |
| `ROBIN_TIMEOUT_SECONDS` | Translation timeout, 1–600 |
| `ROBIN_LOG` | Log level: `error`, `warn`, `info`, `debug`, `trace` |

## Exit codes

| Code | Cause |
| --- | --- |
| `0` | `q`, `--help`, `--version`, `--diagnostics` |
| `1` | Unrecoverable startup or terminal error |
| `2` | Usage error |
| `101` | Panic |
| `129` | `SIGHUP` |
| `130` | `Ctrl-C` / `SIGINT` |
| `143` | `SIGTERM` |

The terminal is restored on every path, including panics and signals.

## Logging

Logs go to `$XDG_STATE_HOME/robin/robin.log`, falling back to `$HOME/.local/state/robin/robin.log`. The level is `warn` by default; `ROBIN_LOG` raises it. The file rotates at 1 MiB and keeps 3 files, is created with mode `0600`, and never contains file contents or translated text.

## Diagnostics

```sh
robin --diagnostics
```

Prints the version, configuration path and whether it was found, the engine, the language pair, watch-root status, the paths of `trans`, `gawk`, and `git`, the embedded language count and the installed `trans` count, terminal capabilities, and the clipboard backend. It never prints file contents.

## Privacy

Translation sends the text you submit to the engine `trans` is configured with (Google by default). Robin stores no keys and writes no translated text to disk or logs. Every other pane works offline, and the only network operation is the translation you request.

## Languages

The translator offers 159 languages embedded at build time from a committed `trans -list-all` fixture. Each is displayed as `English name (code)`, for example `Portuguese (Brazilian) (pt-BR)`. Codes are passed to `trans` verbatim; native names are search-only and never rendered.

## Limitations

- Linux only in v1.
- The GPU reading shows `n/a` when no supported driver is present.
- Bidi controls and zero-width characters are stripped from one-row values such as file names; right-to-left letters still render. Multi-line diff and translation text keeps them to preserve RTL.
- No mouse is required or used.
- A folder with more than 50,000 files is refused with a message; watch a smaller folder.
- Robin never writes to the repository and keeps no session state.
- Robin runs `git` read-only in the watched repository. Git can execute a repository-configured clean filter during `git diff`, so only watch repositories you trust. Textconv and `core.fsmonitor` are disabled; `--no-ext-diff` and literal pathspecs are always used.

## Development

The workspace has four crates:

| Crate | Responsibility |
| --- | --- |
| `core` | Domain types and ports; no I/O |
| `adapters` | `git`, `trans`, `notify`, `arboard`, `sysinfo`, filesystem |
| `tui` | State machine, ratatui rendering, runtime |
| `robin` | CLI, configuration precedence, diagnostics, logging, composition |

Run the same checks as CI with one command:

```sh
scripts/check.sh
```

It builds with the lockfile, lints, checks formatting, runs the workspace tests, and builds the release binary. The toolchain is pinned in `rust-toolchain.toml`.

The language table is generated, not edited by hand:

```sh
scripts/generate-language-table.sh
```

It reads `crates/core/fixtures/trans-list-all.txt` and writes `crates/core/src/language/table.rs`.

## License

This project is licensed under the GNU Affero General Public License v3.0 or later. See [LICENSE](LICENSE).
