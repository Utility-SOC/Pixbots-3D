#!/usr/bin/env bash
# Capture the trailer's shots from the real game: each segment is a scenario script played with a fixed frame time (--fixed-fps 30), its frames
# encoded straight into a clip and deleted (frames are big; the clips are small).
# Usage: tools/trailer/capture.sh OUT_DIR [SIZE]   (SIZE default 1280x720). Needs ffmpeg and a display (DISPLAY; a nested Xephyr works).
set -euo pipefail
cd "$(dirname "$0")/../.."
out="${1:?usage: capture.sh OUT_DIR [SIZE]}"
size="${2:-1280x720}"
mkdir -p "$out"
bin=target/release/pixbots

segment() { # segment NAME FRAMES "GAME SWITCHES" "SCENARIO BEFORE THE BURST"   (ONLY="city boss" reshoots just those)
  local name="$1" frames="$2" switches="$3" before="$4"
  if [ -n "${ONLY:-}" ] && [[ " $ONLY " != *" $name "* ]]; then return; fi
  local tmp="$out/frames_$name"
  mkdir -p "$tmp"
  find "$tmp" -maxdepth 1 -name '*.ppm' -delete
  # shellcheck disable=SC2086
  timeout 1800 "$bin" --size "$size" --fixed-fps 30 $switches --scenario "$before; burst $frames 0 f" --shot "$tmp/s.ppm" >"$out/$name.log" 2>&1 || true
  local n
  n=$(find "$tmp" -maxdepth 1 -name 's_*_f.ppm' | wc -l)
  echo "$name: $n frames"
  if [ "$n" -gt 0 ]; then
    # the scenario numbers pictures s_00 .. s_99, s_100 ...: put them in numeric order (a plain glob sorts s_100 before s_11)
    local k=0 f
    while read -r f; do
      mv "$f" "$tmp/frame_$(printf '%05d' "$k").ppm"
      k=$((k + 1))
    done < <(find "$tmp" -maxdepth 1 -name 's_*_f.ppm' | sort -V)
    ffmpeg -hide_banner -loglevel error -y -framerate 30 -i "$tmp/frame_%05d.ppm" -c:v libx264 -preset slow -crf 18 -pix_fmt yuv420p "$out/$name.mp4"
  fi
  find "$tmp" -maxdepth 1 -name '*.ppm' -delete
  rmdir "$tmp" 2>/dev/null || true
}

segment title 150 "--new-game --new-game-at title" "pause 0.5"
segment city 300 "--terrain city --start-wave 12 --vehicles --procedural-enemies" "until fighting; hud off; autopilot on; wait 5"
segment boss 330 "--terrain wizard --start-wave 10 --bosses --vehicles --procedural-enemies" "until fighting; hud off; autopilot on; wait 3.5"
segment reveal 150 "--terrain gothic" "until fighting; loot 0 1 2 3 4; kill; until cleared; wait 0.6"
segment frank 180 "--cutscene config/cutscenes/frank_garage_a.json" "pause 0.2"
