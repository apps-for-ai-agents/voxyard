#!/bin/bash
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
DIR=${1:?usage: record.sh SCRATCH_DIR [MODEL] [SEED]}
MODEL=${2:-opus}
SEED=${3:-3}
TASK=${TASK:-$HERE/../gallery/town/task.txt}
VOXYARD=$(command -v "${VOXYARD:-voxyard}")
mkdir -p "$DIR"
cp "$TASK" "$DIR/task.txt"
cd "$DIR"
"$VOXYARD" new start.vxy --seed "$SEED" > /dev/null
cp start.vxy world.vxy
echo "$SEED" > seed.txt
printf '{"mcpServers":{"voxyard":{"command":"%s","args":["mcp","world.vxy"]}}}\n' "$VOXYARD" > mcp.json
for v in $(env | grep -o '^CLAUDE[A-Za-z0-9_]*' || true); do unset "$v"; done
export CLAUDE_CODE_DISABLE_CLAUDE_MDS=1
claude -p "$(cat task.txt)" --model "$MODEL" --tools "" --allowedTools mcp__voxyard --strict-mcp-config --mcp-config mcp.json --setting-sources "" --no-session-persistence --permission-mode bypassPermissions --output-format stream-json --verbose < /dev/null > transcript.jsonl
python3 "$HERE/sanitize.py" . "$HERE/session.new" --bin "$VOXYARD"
