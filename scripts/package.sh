#!/usr/bin/env bash
# Packages the release binary and checksum for one tag.
set -euo pipefail

tag="${1:?usage: package.sh <tag>}"
name="robin-${tag}-x86_64-unknown-linux-gnu"
target_dir="${CARGO_TARGET_DIR:-target}"

mkdir -p "dist/$name"
cp "$target_dir/release/robin" "dist/$name/"
cp README.md LICENSE "dist/$name/"
tar -C dist -czf "dist/$name.tar.gz" "$name"
# cd into dist so the checksum file has no "dist/" prefix and
# `sha256sum -c` works in the download directory.
(cd dist && sha256sum "$name.tar.gz" > "$name.tar.gz.sha256")
