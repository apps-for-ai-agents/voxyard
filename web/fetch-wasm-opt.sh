#!/usr/bin/env bash
set -euo pipefail
version="version_134.a"
sha="1d36402f83ccef82f7d53ed5cc4a1f55b73b4e9e141e469397cdcdc33d46f6dd"
dest="${1:-${RUNNER_TEMP:-/tmp}}"
file="binaryen-${version}-x86_64-linux.tar.gz"
mkdir -p "$dest"
curl -sSfL -o "$dest/$file" "https://github.com/WebAssembly/binaryen/releases/download/${version}/${file}"
echo "${sha}  $dest/$file" | sha256sum -c - >&2
tar xzf "$dest/$file" -C "$dest"
echo "$dest/binaryen-${version}/bin/wasm-opt"
