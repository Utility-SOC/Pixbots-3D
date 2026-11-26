#!/usr/bin/env bash
# Run the game exactly as a player would: no switches. Used by the desktop shortcut. Output goes to ~/pixbots3d.log (the last run only).
cd "$(dirname "$0")/.." || exit 1
# Rebuild when the sources changed (cargo does nothing if it is up to date); if the build fails, run the last good binary.
if ! cargo build --release -p pixbots_app >"$HOME/pixbots3d-build.log" 2>&1; then
  [ -x target/release/pixbots ] || { echo "build failed, see ~/pixbots3d-build.log"; exit 1; }
fi
exec target/release/pixbots "$@" >"$HOME/pixbots3d.log" 2>&1
