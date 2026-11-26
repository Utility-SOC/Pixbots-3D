#!/usr/bin/env bash
# Photograph the game and put the pictures on one captioned page. Every mode runs on a throwaway save (the game's sandbox).
#
#   tools/capture.sh [--out DIR] --scenario "STEPS"|FILE [-- GAME ARGS]   drive the game to a moment (see crates/pixbots_app/src/scenario.rs)
#   tools/capture.sh [--out DIR] --burst N EVERY [--at S] [-- GAME ARGS]  N pictures EVERY game seconds apart, from game second S
#   tools/capture.sh [--out DIR] [--at S] [-- GAME ARGS]                  one picture at game second S (default: about 0.6 s in)
#   tools/capture.sh [--out DIR] --live N EVERY [--display :N] [-- GAME ARGS]
#                                                                         the real window, N grabs EVERY real seconds apart; stops when
#                                                                         the window closes (use a nested display, e.g. Xephyr :2)
# Prints the page (DIR/sheet.png) and what each picture shows (DIR/s.txt). DIR defaults to a new folder under /tmp/pixbots-capture.
# Example: tools/capture.sh --scenario "until fighting; kill; until wave 6; until fighting; shot next-table" -- --build starter --stage-plan --start-wave 5
set -euo pipefail
cd "$(dirname "$0")/.."
out=""; mode=single; scenario=""; n=0; every=0; at=""; display="${DISPLAY:-}"
while [ $# -gt 0 ]; do
  case "$1" in
    --out) out="$2"; shift 2;;
    --scenario) mode=scenario; scenario="$2"; shift 2;;
    --burst) mode=burst; n="$2"; every="$3"; shift 3;;
    --live) mode=live; n="$2"; every="$3"; shift 3;;
    --at) at="$2"; shift 2;;
    --display) display="$2"; shift 2;;
    --) shift; break;;
    -h|--help) sed -n '2,13p' "$0"; exit 0;;
    *) echo "unknown option $1 (see --help)"; exit 2;;
  esac
done
game_args=("$@")
[ -n "$out" ] || out="/tmp/pixbots-capture/$(date +%Y%m%d-%H%M%S)"
mkdir -p "$out"; rm -f "$out"/s_*.ppm "$out"/s_*.png "$out"/s.txt "$out"/s.ppm
cargo build --release -p pixbots_app >/dev/null 2>&1 || [ -x target/release/pixbots ] || { echo "build failed"; exit 1; }
log="$out/game.log"
case "$mode" in
  scenario) timeout 300 target/release/pixbots --mute "${game_args[@]}" --shot "$out/s.ppm" --scenario "$scenario" >"$log" 2>&1 || true;;
  burst) timeout 300 target/release/pixbots --mute "${game_args[@]}" --shot "$out/s.ppm" --burst "$n" --burst-every "$every" ${at:+--shot-at "$at"} >"$log" 2>&1 || true;;
  single) timeout 300 target/release/pixbots --mute "${game_args[@]}" --shot "$out/s.ppm" ${at:+--shot-at "$at"} >"$log" 2>&1 || true;;
  live)
    xauto="$HOME/toolbox/bin/xauto"; [ -x "$xauto" ] || { echo "live mode needs ~/toolbox/bin/xauto"; exit 2; }
    secs=$(python3 -c "print(int($n * $every + 8))")
    DISPLAY="$display" timeout -s KILL $((secs + 20)) target/release/pixbots --mute --seconds "$secs" "${game_args[@]}" >"$log" 2>&1 &
    id=""
    for _ in $(seq 1 60); do
      id=$("$xauto" --display "$display" windows 2>/dev/null | grep -i "pixbots" | grep -vi modtools | head -1 | awk '{print $1}')
      [ -n "$id" ] && break; sleep 0.25
    done
    [ -n "$id" ] || { echo "no game window appeared on $display (see $log)"; exit 1; }
    sleep 1
    for k in $(seq 0 $((n - 1))); do
      # stop as soon as the window is gone, so a grab never lands on another window
      "$xauto" --display "$display" windows 2>/dev/null | grep -q "^$id\b" || break
      "$xauto" --display "$display" shot "$out/s_$(printf %02d "$k")_live.png" --window "$id" >/dev/null 2>&1 || break
      echo "$out/s_$(printf %02d "$k")_live.png: real $(python3 -c "print(round($k * $every, 1))") s after the first grab" >>"$out/s.txt"
      sleep "$every"
    done
    wait || true;;
esac
shopt -s nullglob
pics=("$out"/s_*.ppm "$out"/s_*.png "$out"/s.pp[m])  # (a bracket makes s.ppm a pattern, so nullglob drops it when absent)
[ ${#pics[@]} -gt 0 ] || { echo "no pictures (see $log)"; tail -5 "$log"; exit 1; }
IFS=$'\n' pics=($(printf '%s\n' "${pics[@]}" | sort)); unset IFS
python3 -I tools/contact_sheet.py "$out/sheet.png" "${pics[@]}" --stamps "$out/s.txt"
[ -f "$out/s.txt" ] && cat "$out/s.txt"
grep -E '^\[scenario\]|gave up' "$log" | grep -v pictures || true
echo "page: $out/sheet.png"
