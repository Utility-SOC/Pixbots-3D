#!/usr/bin/env bash
# Open the Pixbots modtools (the egui windows). After a code update they rebuild first, which can take a few minutes: a progress window says
# so (zenity, or a desktop notification), and a second double-click while one is starting or open only says it is on its way.
cd "$(dirname "$0")/.." || exit 1
log="$HOME/pixbots3d-tools.log"
say() { notify-send -a "Pixbots modtools" "Pixbots modtools" "$1" 2>/dev/null || true; }
exec 9>"${XDG_RUNTIME_DIR:-/tmp}/pixbots-modtools.lock"
if ! flock -n 9; then
  say "Already starting or open: one moment."
  exit 0
fi
build() {
  if [ ! -x target/release/pixbots ]; then cargo build --release -p pixbots_app || return 1; fi
  cargo build --release -p pixbots_tools --features gui
}
: >"$log"
build >>"$log" 2>&1 &
pid=$!
sleep 1
if kill -0 "$pid" 2>/dev/null; then
  # still building: show it (the window closes itself when the build ends)
  if command -v zenity >/dev/null; then
    ( while kill -0 "$pid" 2>/dev/null; do echo "# Building the mod tools after an update (it waits for any other build first). A few minutes at most."; sleep 2; done; echo 100 ) |
      zenity --progress --pulsate --auto-close --no-cancel --title "Pixbots modtools" --text "Building the mod tools..." --width 460 2>/dev/null &
  else
    say "Building the mod tools after an update: a few minutes at most."
  fi
fi
if ! wait "$pid"; then
  say "The mod tools did not build: see ~/pixbots3d-tools.log"
  command -v zenity >/dev/null && zenity --error --title "Pixbots modtools" --text "The mod tools did not build. Details are in ~/pixbots3d-tools.log" 2>/dev/null
  exit 1
fi
exec target/release/pixbots_tools gui . >>"$log" 2>&1
