#!/usr/bin/env bash
# Open the Pixbots modtools (the egui windows). Builds them on first use; the game's own binary is built too if it is missing (for the Render buttons).
cd "$(dirname "$0")/.." || exit 1
if [ ! -x target/release/pixbots ]; then
  cargo build --release -p pixbots_app >"$HOME/pixbots3d-tools.log" 2>&1 || { echo "the game did not build, see ~/pixbots3d-tools.log"; exit 1; }
fi
exec cargo run --release -q -p pixbots_tools --features gui -- gui . >>"$HOME/pixbots3d-tools.log" 2>&1
