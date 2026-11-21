#!/usr/bin/env bash
# Run the game exactly as a player would: no switches. Used by the desktop shortcut. Output goes to ~/pixbots3d.log (the last run only).
cd "$(dirname "$0")/.." || exit 1
if [ ! -x target/release/pixbots ]; then
  cargo build --release >"$HOME/pixbots3d.log" 2>&1 || { echo "build failed, see ~/pixbots3d.log"; exit 1; }
fi
exec target/release/pixbots "$@" >"$HOME/pixbots3d.log" 2>&1
