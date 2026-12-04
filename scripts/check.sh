#!/usr/bin/env bash
# Runs the same checks locally and in CI (see .ai-instructions/core/ci-cd.md).
set -euo pipefail

cargo build --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo fmt --all -- --check
cargo test --workspace --locked
cargo build --release --locked -p robin
