#!/usr/bin/env bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/.." && pwd)"
cd "$root"
RUSTUP_TOOLCHAIN="${RUSTUP_TOOLCHAIN:-1.100.0}" cargo build -j "${JOBS:-4}" -p voxyard-wasm --target wasm32-unknown-unknown --profile wasm
raw="$root/target/wasm32-unknown-unknown/wasm/voxyard_wasm.wasm"
opt="${WASM_OPT:-wasm-opt}"
if command -v "$opt" >/dev/null 2>&1 || [ -x "$opt" ]; then
  "$opt" -Oz --enable-bulk-memory --enable-bulk-memory-opt --enable-nontrapping-float-to-int --enable-sign-ext --enable-mutable-globals --enable-multivalue --enable-reference-types --strip-debug --strip-producers "$raw" -o "$here/voxyard.wasm"
else
  echo "wasm-opt not found, copying the unoptimized module" >&2
  cp "$raw" "$here/voxyard.wasm"
fi
mkdir -p "$here/dist"
out="$here/dist/viewer.html"
marker='<script src="viewer.js"></script>'
grep -qF "$marker" "$here/index.html"
{
  awk -v m="$marker" 'index($0, m) { exit } { print }' "$here/index.html"
  printf '<script>window.VOXYARD_WASM_B64="'
  base64 < "$here/voxyard.wasm" | tr -d '\n'
  printf '";</script>\n'
  if [ -f "$here/demo.vxy" ]; then
    printf '<script>window.VOXYARD_DEMO_B64="'
    base64 < "$here/demo.vxy" | tr -d '\n'
    printf '";</script>\n'
  fi
  printf '<script>\n'
  cat "$here/viewer.js"
  printf '</script>\n'
  awk -v m="$marker" 'found { print } index($0, m) { found = 1 }' "$here/index.html"
} > "$out"
wasm_size=$(wc -c < "$here/voxyard.wasm" | tr -d ' ')
html_size=$(wc -c < "$out" | tr -d ' ')
echo "web/voxyard.wasm ${wasm_size} bytes"
echo "web/dist/viewer.html ${html_size} bytes"
