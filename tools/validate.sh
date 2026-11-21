#!/usr/bin/env bash
# Serious validation. Needs a display for the GL steps. Exit status = number of failed steps.
#   1 build, 2 unit and integration tests (incl. the per-family stuck-enemy soak), 3 perf gate (determinism hash + tick time),
#   4 story data, 5 GL smoke per terrain family (renders, no GL error, image not blank), 6 frame time per family (12 enemies firing),
#   7 garage editor (a scripted edit session runs, saves and reloads; the panel draws),
#   8 War Room (a learning run plans and learns, learned.json saves and reloads, the panel draws, a broken file is kept aside).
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
step "7 garage editor (scripted edits, energy view, panel, save)"
export PIXBOTS3D_DATA=/tmp/validate_data; rm -rf "$PIXBOTS3D_DATA"; home_save="$PIXBOTS3D_DATA/loadouts"
r=$(timeout 90 target/release/pixbots --garage-script "grant Weapon_Mount 0; grant Amplifier 1; select Weapon_Mount 0; place torso -1 -1; select Amplifier 1; place torso 1 1; rotate torso 1 1; undo; redo; flow on; save" --garage-u 1 --garage-cursor 0,-202 --warmup 5 --shot /tmp/validate_shots/editor.ppm 2>&1)
echo "$r" | grep -q "placed weapon mount" && echo "$r" | grep -q "placed amplifier" && echo "$r" | grep -q "\[garage\] saved" && echo "$r" | grep -q "err=0" && ok "scripted edits ran, saved, rendered" || bad "editor script: $(echo "$r" | grep -E "garage|error" | head -3)"
# the panel is drawn at the right: a dark box with light text, so its region must not be flat
sd=$(convert /tmp/validate_shots/editor.ppm -crop 340x230+1002+70 -colorspace Gray -format "%[fx:standard_deviation]" info: 2>/dev/null)
awk "BEGIN{exit !($sd > 0.05)}" && ok "garage panel drawn (stddev $sd)" || bad "garage panel looks blank (stddev $sd)"
# the saved loadout must load back through the same loader
saved=$(ls -t "$home_save"/*.json 2>/dev/null | head -1)
[ -n "$saved" ] && target/release/pixbots --build "$saved" --garage --garage-u 1 --shot /tmp/validate_shots/reload.ppm --warmup 5 2>&1 | grep -q "err=0" && ok "saved loadout reloads" || bad "saved loadout does not reload ($saved)"
# and a bare --build name finds the edited copy first (the default launch is unchanged when nothing was saved)
target/release/pixbots --build full_auto --garage --garage-u 1 --shot /tmp/validate_shots/byname.ppm --warmup 5 2>&1 | grep -q "err=0" && ok "bare name resolves with a saved copy present" || bad "bare name with a saved copy"
unset PIXBOTS3D_DATA
step "8 War Room (learn, plan, save, reload, panel)"
export PIXBOTS3D_DATA=/tmp/validate_learn; rm -rf "$PIXBOTS3D_DATA"
r=$(timeout 100 target/release/pixbots --learn --auto-waves --fire --enemies 0 --seconds 40 --no-vsync --warmup 10 2>&1)
echo "$r" | grep -q "learned: dominance" && echo "$r" | grep -qE "\[warroom\] wave [0-9]+: [0-9]+x type" && ok "waves planned and learned from" || bad "learning run: $(echo "$r" | grep -E "warroom|error|panick" | head -3)"
waves=$(python3 -I -c "import json;d=json.load(open('$PIXBOTS3D_DATA/learned.json'));assert d['version']==1 and d['waves_seen']>=1 and 0<=d['model']['pressure']<=4;print(d['waves_seen'])" 2>/dev/null)
[ -n "$waves" ] && ok "learned.json saved ($waves waves, valid)" || bad "learned.json missing or invalid"
r=$(timeout 60 target/release/pixbots --warroom-tab 1 --garage-u 1 --warmup 5 --shot /tmp/validate_shots/warroom.ppm 2>&1)
echo "$r" | grep -q "waves seen" && ok "a second launch reads it back" || bad "reload: $(echo "$r" | grep warroom | head -2)"
sd=$(convert /tmp/validate_shots/warroom.ppm -crop 860x300+253+60 -colorspace Gray -format "%[fx:standard_deviation]" info: 2>/dev/null)
awk "BEGIN{exit !($sd > 0.05)}" && ok "War Room panel drawn (stddev $sd)" || bad "War Room panel blank (stddev $sd)"
# a broken learned.json must be set aside, never overwritten
echo "not json" > "$PIXBOTS3D_DATA/learned.json"
timeout 60 target/release/pixbots --learn --garage --garage-u 1 --warmup 5 --shot /tmp/validate_shots/warroom_bad.ppm 2>&1 | grep -q "could not be read" && [ -f "$PIXBOTS3D_DATA/learned.json.bad" ] && ok "a broken learned.json is kept aside" || bad "broken learned.json handling"
unset PIXBOTS3D_DATA
echo; echo "validate: $fail failed"; exit $fail
