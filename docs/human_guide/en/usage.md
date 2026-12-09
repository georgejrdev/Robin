[README](../../../README.md) | English | [Português](../pt-BR/usage.md)

# Usage

## Start

```sh
robin [PATH] [OPTIONS]
```

`PATH` is the start directory and defaults to the current directory. It must exist and be a directory, or Robin exits with status 1. Inside a repository, that directory is the watched root by default; outside one, the tree still lists files and the git panes say there is no repository.

`--watch <DIR>` points the watched root somewhere else, `--config <FILE>` reads another configuration file, and `--diagnostics` prints the environment and exits. The project [README](../../../README.md#usage) tabulates every option.

## Move around

Seven blocks share the screen: `[1]` the file tree, `[2]` the watched files, `[3]` tools, the unkeyed system monitor, `[4]` git status, `[5]` git log, and the shortcut guide below `[5]`.

- `1`–`5` focus a numbered block; `Tab` and `Shift-Tab` cycle through them.
- `j` / `k` or `Up` / `Down` move the selection; `Home` / `End` and `PageUp` / `PageDown` jump.
- `a` runs the focused block's action: re-point `[2]`, or open the translator from `[3]`.
- `d` or `Enter` opens the diff for the selected file.
- `q` quits with status 0; `Ctrl-C` quits with status 130.
- `Ctrl-Z` suspends Robin; `SIGCONT` resumes it.

The guide below `[5]` always describes the surface that owns the keyboard, so it changes as soon as a modal opens.

## The file tree

`[1]` lists the repository, respecting `.gitignore`, hiding `.git`, and not following symlinks. `Left` / `Right` collapse and expand a directory, and `d` or `Enter` opens the diff of the selected file.

The tree refreshes when files change, and a 5 s poll covers anything the watcher misses. A refresh keeps collapsed folders, the selected path, and the scroll position, so a build running in another terminal does not move the cursor.

## The watched files

`[2]` lists every file under the watched root — inside or outside a repository, with no extension filter. Rows appear and disappear as files are created, changed, or removed.

A file that changed since its row was last selected carries `● M` (modified, yellow) or `● N` (created, green); the marker clears when you select or open the row. The path is shown relative to the watched root, wrapped to at most three lines, and the diff title shows the full path.

A folder above 50,000 files is refused with a message instead of being listed. Point `[2]` at a smaller folder.

## Watch another folder

There are four ways to move the watched root:

| Where | How |
| --- | --- |
| Startup | `robin . --watch ../sibling` |
| `[2]` | Press `a`, type a path, `Enter` to confirm, `Esc` to cancel |
| Configuration file | `watch_root = "../sibling"` |
| Environment | `ROBIN_WATCH_ROOT=../sibling` |

The path is absolute, starts with `~/` (or is `~` alone for your home directory), or is relative to the repository root — the start directory when there is no repository. `robin --diagnostics` prints the resolved absolute path.

A diff is always resolved against the repository that contains the selected file, so watching another repository still shows that repository's diff rather than an "outside the repository" message.

## Tools and the system monitor

`[3]` lists the external tools Robin uses and whether each one was found; `a` or `Enter` opens the translator.

The unkeyed block beside it shows CPU, GPU, and RAM. A machine without a supported GPU driver reads `n/a` for the GPU, and the rest of the monitor keeps working. The block has no keys because it has no actions.

## Git panes

`[4]` shows the working-tree status and `[5]` the log. Both are read-only and never write to the repository.

They refresh on file events, with a 2 s poll as a fallback, and keep the last good data when a git call fails. Without a repository both panes explain the state instead of failing.

Robin runs `git` read-only, but git can execute a repository-configured clean filter during `git diff`. Only watch repositories you trust.

## Diff

`d` or `Enter` in `[1]` or `[2]` opens the working-tree diff for the selected file.

| Key | Action |
| --- | --- |
| `j` / `k`, `Up` / `Down` | Scroll one line |
| `PageUp` / `PageDown` | Scroll ten lines |
| `Home` / `End` | First or last line |
| `Esc` or `q` | Close |

Added and removed lines keep their glyph and get distinct backgrounds. A diff above 2 MiB or 20,000 lines, or a binary file, gets an explicit state instead of a silent truncation.

## Translate

`a` or `Enter` in `[3]` opens the translator. The modal has one input and one output panel — `Original` and `Result` — each with its own language.

| Key | Action |
| --- | --- |
| Printable characters | Write in the input |
| `Enter` | Translate |
| `Alt+V` / `Ctrl+V` | Paste the clipboard and translate |
| `Alt+Y` / `Ctrl+Y` | Copy the result |
| `Alt+S` | Choose the source language |
| `Alt+T` | Choose the target language |
| `Ctrl+U` | Clear the input |
| `Esc` | Close the modal |

Every action is a chord: plain `v`, `y`, `s`, and `t` always type, because a sentence can start with any of them. The modal repeats these keys on its last two rows.

The language list holds the 159 languages that `trans` reports, shown as `English name (code)`. Type to filter by code, English name, or native name; `Ctrl+J` / `Ctrl+K` and `Ctrl+N` / `Ctrl+P` move; `Enter` selects; `Esc` cancels and keeps the previous value. The list opens on the current language and draws a scrollbar whenever the filtered set does not fit.

Translation runs `trans -b` locally with the text on stdin and a 10 s timeout. If `trans` is missing, the modal says so and the rest of Robin keeps working.

## Configure

The file is `$XDG_CONFIG_HOME/robin/config.toml`, falling back to `$HOME/.config/robin/config.toml`, and it is optional. Precedence is CLI > environment > file > default.

Unknown keys, unknown language codes, and invalid values warn and fall back to the default instead of stopping the launch. The project [README](../../../README.md#configuration) tabulates the configuration keys and the environment variables.

## Logs and diagnostics

Logs go to `$XDG_STATE_HOME/robin/robin.log`, falling back to `$HOME/.local/state/robin/robin.log`. The level is `warn` by default and `ROBIN_LOG` raises it. The file rotates at 1 MiB, keeps three files, is created with mode `0600`, and never contains file contents or translated text.

```sh
robin --diagnostics
```

It prints the facts a bug report needs — version, configuration path, engine, language pair, watch root, tool paths, language counts, terminal capabilities, and clipboard backend — and never file contents.

## Troubleshooting

| Symptom | Cause | Fix |
| --- | --- | --- |
| The translator reports a missing engine | `trans` is not on `PATH` | Install `translate-shell` and re-run `robin --diagnostics` |
| Copy does nothing | The compositor offers no clipboard backend | Read the message in the modal; on Wayland, use a compositor with data-control support |
| The GPU reads `n/a` | No supported GPU driver | Expected; CPU and RAM keep working |
| `[2]` refuses a folder | More than 50,000 files | Watch a smaller folder |
| The diff reports too large or not text | Above 2 MiB or 20,000 lines, or a binary file | Use `git diff` in a terminal |
| The shell is broken after a crash | The terminal was not restored | Run `reset` and report it with `robin --diagnostics` |
