#!/usr/bin/env bash
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/../.." && pwd)"
work="${WORK:-$here/.work}"
jar_url=https://piston-data.mojang.com/v1/objects/3872a7f07a1a595e651aef8b058dfc2bb3772f46/server.jar
jar_sha1=3872a7f07a1a595e651aef8b058dfc2bb3772f46
jobs="${JOBS:-16}"

build_voxyard() {
  (cd "$repo" && cargo build --release --locked -j "$jobs" -p voxyard) >&2
  echo "$repo/target/release/voxyard"
}

fetch_vanilla() {
  local jar="$work/vanilla/server-26.1.jar"
  if [ ! -f "$jar" ]; then
    mkdir -p "$work/vanilla"
    curl -sSfL "$jar_url" -o "$jar"
  fi
  echo "$jar_sha1  $jar" | sha1sum -c - >&2
  echo "$jar"
}

node_deps() {
  (cd "$here" && { [ -d node_modules/mineflayer ] || npm ci --no-audit --no-fund; }) >&2
}

cmd="${1:-}"
shift || true
out="${OUT:-$here/out/$cmd-$(date -u +%Y%m%dT%H%M%SZ)}"
case "$cmd" in
  vanilla)
    node_deps
    vx="$(build_voxyard)"
    jar="$(fetch_vanilla)"
    rm -rf "$work/server-vanilla"
    node "$here/run.js" --voxyard "$vx" --jar "$jar" --server-dir "$work/server-vanilla" --out "$out" "$@"
    ;;
  voxyard)
    node_deps
    vx="$(build_voxyard)"
    node "$here/run.js" --voxyard "$vx" --out "$out" "$@"
    ;;
  footprint)
    node_deps
    vx="$(build_voxyard)"
    srv="$work/server-vanilla"
    jvm="$(dirname "$(dirname "$(readlink -f "$(command -v java)")")")"
    du -sbL "$work/vanilla/server-26.1.jar" "$srv/libraries" "$srv/versions" "$jvm" "$here/node_modules" "$vx"
    du -sbL "$(dirname "$(command -v node)")/node"
    ;;
  *)
    echo "usage: run.sh voxyard|vanilla|footprint [run.js options]" >&2
    exit 2
    ;;
esac
