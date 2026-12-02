#!/usr/bin/env bash
set -euo pipefail

# Launch a local LAN server + 2 windowed clients to test game types, map types, and plugins.
# Usage:
#   tools/test_lan.sh [game_type] [map_type] [plugins_csv]
# Example:
#   tools/test_lan.sh teams city
#   tools/test_lan.sh coop forest
#   tools/test_lan.sh ffa arena my_mod

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

GAME_TYPE="${1:-ffa}"
MAP_TYPE="${2:-city}"
PLUGINS="${3:-}"
PORT="${LAN_PORT:-47810}"
BIN="${ROOT}/target/release/pixbots"

if [[ ! -x "$BIN" ]]; then
  cargo build --release -p pixbots_app
fi

SERVER_ARGS=(
  --server
  --port "$PORT"
  --name "Test_${GAME_TYPE}_${MAP_TYPE}"
  --game-type "$GAME_TYPE"
  --map-type "$MAP_TYPE"
  --min-players 2
  --max-players 4
)
if [[ -n "$PLUGINS" ]]; then
  SERVER_ARGS+=(--plugins "$PLUGINS")
fi

"$BIN" "${SERVER_ARGS[@]}" &
SERVER_PID=$!
trap 'kill "$SERVER_PID" 2>/dev/null || true' EXIT

sleep 0.5
"$BIN" --connect "127.0.0.1:${PORT}" --player-name "Player1" &
P1_PID=$!
"$BIN" --connect "127.0.0.1:${PORT}" --player-name "Player2" &
P2_PID=$!

wait "$P1_PID" "$P2_PID"
