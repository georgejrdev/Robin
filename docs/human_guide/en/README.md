[README](../../../README.md) | English | [Português](../pt-BR/README.md)

# Robin — user guide

Robin is a keyboard-first terminal workbench for a Linux repository. It shows the repository tree, the files under a watched folder, git status and log, and the machine load on one screen, and opens a diff and a translator over them without leaving the keyboard.

This guide explains how to install Robin, what each block does, and how to move around it. The project [README](../../../README.md) holds the reference tables: the complete key map, the configuration keys, the environment variables, and the exit codes.

## Features

- Seven blocks: `[1]` the repository tree, `[2]` the watched files, `[3]` tools, an unkeyed system monitor, `[4]` git status, `[5]` git log, and a shortcut guide below `[5]`.
- `[2]` follows a watched root live and marks a changed row with `● M` or `● N` until you select or open it.
- `[1]`, `[4]`, and `[5]` refresh within a second, with a 5 s tree poll and a 2 s git poll as a fallback; the tree keeps its folded folders and selection.
- The diff overlay renders the working-tree diff against the repository that contains the file.
- The translator has independent source and target selectors over 159 languages, paste, translate, and copy, and repeats its own keys on the last two rows.
- Git is optional: without a repository the git panes explain the state instead of failing.

The project [README](../../../README.md) lists every block and the complete key map.

## What you need

- Linux with X11 or Wayland, and a truecolor terminal; tmux works.
- `git` is optional: without a repository the git panes show a message instead of failing.
- Translation needs `translate-shell` (`trans`) and `gawk` on `PATH`, and `trans` itself needs `bash` or `zsh`. Every other block works without them.

## Install

```sh
cargo install --path crates/robin
```

See [installation](installation.md) for a release tarball, the pinned toolchain, and verification steps.

## First run

```sh
cd ~/project
robin .
```

Seven blocks appear: `[1]` the file tree, `[2]` the watched files, `[3]` tools, the unkeyed system monitor, `[4]` git status, `[5]` git log, and a shortcut guide below `[5]`. Press `1`–`5` to focus a block, `Tab` to cycle, and `q` to quit. [usage](usage.md) walks through each block.

## Migrating from 0.1.0

Version 0.2.0 changes three things a returning user will notice.

1. **Copy is `Alt+Y` or `Ctrl+Y`.** `Alt+C` no longer exists: it sat next to `Ctrl+C`, which quits.
2. **Plain letters type.** In the translator, `S`, `T`, `V`, and `Y` insert that letter now, because a sentence can start with any of them. The actions moved to chords: `Alt+S` source, `Alt+T` target, `Alt+V` paste, `Alt+Y` copy. `Ctrl+S` and `Ctrl+T` no longer open the language list either.
3. **Relative watch paths follow the repository.** `--watch`, `watch_root`, `ROBIN_WATCH_ROOT`, and the `[A]` prompt resolve a relative path against the repository root, not the directory you started from. `--watch ../sibling` means "the folder next to this repository", and `~/logs` still means your home logs folder.

The translator panels also lost their `[1]`/`[2]` prefixes, which read as a way to switch between them; the two panels are one input and one output. Nothing else in the key map changed.

## Where the keys are

The complete key map lives in the project [README](../../../README.md#keys). Inside the app, the pane below `[5]` lists the keys of whatever surface owns the keyboard, and the translator repeats its own keys on the last two rows of the modal.

## Configure

The file is `$XDG_CONFIG_HOME/robin/config.toml`, falling back to `$HOME/.config/robin/config.toml`, and it is optional. Precedence is CLI > environment > file > default, and unknown keys or invalid values warn and fall back instead of stopping the launch. The project [README](../../../README.md#configuration) tabulates the configuration keys and the environment variables.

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

## Privacy

Translation sends the text you submit to the engine `trans` is configured with (Google by default). Robin stores no keys and writes no translated text to disk or logs.

## Limitations

- Linux only in v1, with no mouse support.
- The GPU reading is `n/a` when no supported driver is present.
- A folder with more than 50,000 files is refused; watch a smaller folder.
- Robin never writes to the repository and keeps no session state.
- Git runs read-only, but a repository-configured clean filter can run during `git diff`, so only watch repositories you trust.

## License

GNU Affero General Public License v3.0 or later. See [LICENSE](../../../LICENSE).
