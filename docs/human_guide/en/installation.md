[README](../../../README.md) | English | [Português](../pt-BR/installation.md)

# Installation

## Requirements

- Linux with X11 or Wayland.
- A modern truecolor terminal. The layout is correct at 120×40 and usable at 80×24; tmux is supported.
- `git` is optional.
- `translate-shell` (`trans`) and `gawk` on `PATH` for translation; `trans` itself needs `bash` or `zsh`. Robin reports a missing tool at startup and keeps every other block working.

## Build from source

```sh
cargo build --release
cargo install --path crates/robin
```

The binary is `robin`, and the version comes from `Cargo.toml`. The toolchain is pinned in `rust-toolchain.toml`, so `rustup` installs the right one on the first build.

## From a release

Each `v*` tag publishes `robin-<tag>-x86_64-unknown-linux-gnu.tar.gz` and its `.sha256` on the GitHub releases page. The archive contains the binary, `README.md`, and `LICENSE`.

```sh
VERSION=v0.2.0
curl -LO "https://github.com/georgejrdev/Robin/releases/download/${VERSION}/robin-${VERSION}-x86_64-unknown-linux-gnu.tar.gz"
curl -LO "https://github.com/georgejrdev/Robin/releases/download/${VERSION}/robin-${VERSION}-x86_64-unknown-linux-gnu.tar.gz.sha256"
sha256sum -c "robin-${VERSION}-x86_64-unknown-linux-gnu.tar.gz.sha256"
tar -xzf "robin-${VERSION}-x86_64-unknown-linux-gnu.tar.gz"
install -Dm755 "robin-${VERSION}-x86_64-unknown-linux-gnu/robin" ~/.local/bin/robin
```

The release binary is built on Ubuntu 22.04 (glibc 2.35), so it runs on Ubuntu 22.04+ and Debian 12+. A build on a newer distribution may require a newer glibc.

## Verify the installation

```sh
robin --version
robin --diagnostics
```

`--diagnostics` prints the version, the configuration path and whether it was found, the engine, the language pair, the watch-root status, the paths of `trans`, `gawk`, and `git`, the embedded language count beside the installed `trans` count, the terminal capabilities, and the clipboard backend. It never prints file contents.

## Troubleshooting

| Symptom | Cause | Fix |
| --- | --- | --- |
| The translator says the engine is missing | `trans` is not on `PATH` | Install `translate-shell`; re-run `robin --diagnostics` |
| Copy does nothing | The compositor has no clipboard backend | Read the message in the modal; on Wayland, use a compositor with data-control support |
| The release binary fails to start | glibc older than 2.35 | Build from source on that distribution |
| The monitor shows `n/a` | No supported GPU driver | Expected; the rest of the monitor still works |

If the app ever exits without restoring your shell, run `reset`. That is a bug worth reporting with the `robin --diagnostics` output.
