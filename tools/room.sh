#!/usr/bin/env bash
# DebugRoom-style windowed run (needs a display). Prints one ROOM_SUMMARY line. Uses --no-vsync because the CPU
# downclocks under vsync and skews the canary. Usage: tools/room.sh [seconds] [extra args]
cd "$(dirname "$0")/.." || exit 1
S="${1:-10}"; shift
exec target/release/pixbots --seconds "$S" --warmup 60 --no-vsync "$@"
