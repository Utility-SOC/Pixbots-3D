#!/usr/bin/env bash
# Serious validation. Needs a display for the GL steps. Exit status = number of failed steps.
#   1 build, 2 unit and integration tests (incl. the per-family stuck-enemy soak), 3 perf gate (determinism hash + tick time),
#   4 story data, 5 GL smoke per terrain family (renders, no GL error, image not blank), 6 frame time per family (12 enemies firing).
# Usage: tools/validate.sh [--quick]   (--quick skips steps 5 and 6)
cd "$(dirname "$0")/.." || exit 1
fail=0
step() { echo; echo "== $1"; }
ok() { echo "   PASS: $1"; }
bad() { echo "   FAIL: $1"; fail=$((fail+1)); }
step "1 build"; cargo build --release 2>&1 | grep -E "^error" && bad "build" || ok "build"
step "2 tests"; out=$(cargo test --workspace --release 2>&1); echo "$out" | grep -E "test result|FAILED|panicked"
echo "$out" | grep -qE "FAILED|panicked|^error" && bad "tests" || ok "tests"
step "3 perf gate"; python3 -I tools/perf_gate.py 2>&1 | tail -2 | grep -q "PASS" && ok "perf gate" || bad "perf gate"
step "4 story data"; python3 -I tools/validate_story.py && ok "story" || bad "story"
[ "$1" = "--quick" ] && { echo; echo "validate (quick): $fail failed"; exit $fail; }
if pgrep -x pixbots >/dev/null; then echo "   FAIL: another pixbots is running (it steals the GPU and wrecks frame times): close it first"; fail=$((fail+1)); exit $fail; fi
mkdir -p /tmp/validate_shots
step "5 GL smoke per terrain family"
for f in mat farmland industrial gothic desert wetland forest cavern hyper city fort canyon wizard megacity crash aftermath; do
  r=$(timeout 90 target/release/pixbots --wave --terrain "$f" --nests 1 --free 0.0,0.9,300 --shot /tmp/validate_shots/$f.ppm --seconds 5 --warmup 90 2>&1 | grep "\[shot\]" | tail -1)
  sd=$(convert /tmp/validate_shots/$f.ppm -colorspace Gray -format "%[fx:standard_deviation]" info: 2>/dev/null)
  if echo "$r" | grep -q "err=0" && awk "BEGIN{exit !($sd > 0.03)}"; then ok "$f renders (stddev $sd)"; else bad "$f ($r, stddev $sd)"; fi
done
step "6 frame time per family (12 enemies firing, no vsync)"
for f in mat gothic forest cavern hyper city megacity aftermath; do
  j=$(timeout 120 tools/room.sh 6 --wave --enemies 12 --fire --terrain "$f" --nests 1 2>&1 | grep ROOM_SUMMARY | sed 's/^ROOM_SUMMARY //')
  p95=$(echo "$j" | python3 -I -c "import sys,json;print(json.load(sys.stdin)['p95_ms'])" 2>/dev/null)
  if [ -n "$p95" ] && awk "BEGIN{exit !($p95 <= 33)}"; then ok "$f p95 $p95 ms"; else bad "$f p95 '$p95'"; fi
done
for room in "shop --theme felt" "shop --theme felt --story-at 150" "shop --map l --theme felt --terrain gothic --nests 1 --story-at 150"; do
  j=$(timeout 120 tools/room.sh 6 --wave --enemies 12 --fire --room $room 2>&1 | grep ROOM_SUMMARY | sed 's/^ROOM_SUMMARY //')
  p95=$(echo "$j" | python3 -I -c "import sys,json;print(json.load(sys.stdin)['p95_ms'])" 2>/dev/null)
  if [ -n "$p95" ] && awk "BEGIN{exit !($p95 <= 33)}"; then ok "room $room p95 $p95 ms"; else bad "room $room p95 '$p95'"; fi
done
echo; echo "validate: $fail failed"; exit $fail
