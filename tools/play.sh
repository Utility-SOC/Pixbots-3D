#!/usr/bin/env bash
# Run the game as a player would (the desktop shortcuts use this). Output goes to ~/pixbots3d.log (the last run only).
# It never waits in silence: an up-to-date game starts at once; a stale one is rebuilt with a desktop note first; and while another build holds
# cargo's lock (an agent at work), the last built game starts at once instead of queueing behind it (2026-11-26: nine clicks queued, then all
# nine games opened together when the lock came free).
cd "$(dirname "$0")/.." || exit 1
bin=target/release/pixbots
note() { command -v notify-send >/dev/null 2>&1 && notify-send -a "Pixbots" "Pixbots" "$1"; true; }
# stale: no binary, or a source, a manifest or an embedded table newer than it
stale() {
  [ ! -x "$bin" ] && return 0
  [ -n "$(find crates config/tables Cargo.toml Cargo.lock -newer "$bin" \( -name '*.rs' -o -name '*.toml' -o -name '*.lock' -o -name '*.json' \) -print -quit 2>/dev/null)" ]
}
if stale; then
  mkdir -p target/release
  if flock -n target/release/.cargo-lock true 2>/dev/null; then
    note "Rebuilding the game with the latest changes (about a minute)..."
    if ! cargo build --release -p pixbots_app >"$HOME/pixbots3d-build.log" 2>&1; then
      [ -x "$bin" ] || { note "The build failed and there is no earlier game to run: see ~/pixbots3d-build.log"; exit 1; }
      note "The build failed: starting the last built game (see ~/pixbots3d-build.log)"
    fi
  elif [ -x "$bin" ]; then
    note "Another build is running: starting the last built game"
  else
    note "Another build is running and there is no game built yet: try again in a minute"
    exit 1
  fi
fi
exec "$bin" "$@" >"$HOME/pixbots3d.log" 2>&1
