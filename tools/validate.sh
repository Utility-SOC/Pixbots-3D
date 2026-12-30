#!/usr/bin/env bash
# Serious validation. Needs a display for the GL steps. Exit status = number of failed steps.
#   1 build, 2 unit and integration tests (incl. the per-family stuck-enemy soak), 3 perf gate (determinism hash + tick time),
#   4 story data, 5 GL smoke per terrain family (renders, no GL error, image not blank), 6 frame time per family (12 enemies firing),
#   7 garage editor (a scripted edit session runs, saves and reloads; the panel draws),
#   9 packets (the packet fight renders with a charge meter; spicy enemies hit harder; all six tiers parse),
#   10 Major Tom provoked (a hostile cat swats or pounces and slams),
#   11 characters (the reps, Frank and Major Tom render on the plain stage and as cutscene actors; every story scene plays),
#   12 body kits (all eight render on the bot, an unknown name is harmless, a fight with kitted bots renders) the paint shop (shut until wave 20, buys, saves, recolours) and the six companion drones,
#   13 shop shelves (the vendors' bays are the default shop room, render at stock 0 and 1 and differ, a bad --stock spec is harmless),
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
r=$(timeout 90 target/release/pixbots --build starter --garage-script "grant Weapon_Mount 0; grant Amplifier 1; select Weapon_Mount 0; place torso -1 -1; select Amplifier 1; place torso 1 1; rotate torso 1 1; undo; redo; flow on; save" --garage-u 1 --garage-cursor 0,-202 --warmup 5 --shot /tmp/validate_shots/editor.ppm 2>&1)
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
r=$(timeout 100 target/release/pixbots --no-packets --learn --auto-waves --fire --enemies 0 --seconds 40 --no-vsync --warmup 10 2>&1)
echo "$r" | grep -q "learned: dominance" && echo "$r" | grep -qE "\[warroom\] wave [0-9]+: [0-9]+x type" && ok "waves planned and learned from" || bad "learning run: $(echo "$r" | grep -E "warroom|error|panick" | head -3)"
waves=$(python3 -I -c "import json;d=json.load(open('$PIXBOTS3D_DATA/learned.json'));assert d['version']==2 and d['waves_seen']>=1 and 0<=d['model']['pressure']<=4;print(d['waves_seen'])" 2>/dev/null)
[ -n "$waves" ] && ok "learned.json saved ($waves waves, valid)" || bad "learned.json missing or invalid"
r=$(timeout 60 target/release/pixbots --warroom-tab 1 --garage-u 1 --warmup 5 --shot /tmp/validate_shots/warroom.ppm 2>&1)
echo "$r" | grep -q "waves seen" && ok "a second launch reads it back" || bad "reload: $(echo "$r" | grep warroom | head -2)"
sd=$(convert /tmp/validate_shots/warroom.ppm -crop 860x300+253+60 -colorspace Gray -format "%[fx:standard_deviation]" info: 2>/dev/null)
awk "BEGIN{exit !($sd > 0.05)}" && ok "War Room panel drawn (stddev $sd)" || bad "War Room panel blank (stddev $sd)"
# a broken learned.json must be set aside, never overwritten
echo "not json" > "$PIXBOTS3D_DATA/learned.json"
timeout 60 target/release/pixbots --learn --garage --garage-u 1 --warmup 5 --shot /tmp/validate_shots/warroom_bad.ppm 2>&1 | grep -q "could not be read" && [ -f "$PIXBOTS3D_DATA/learned.json.bad" ] && ok "a broken learned.json is kept aside" || bad "broken learned.json handling"
unset PIXBOTS3D_DATA
step "9 packets, charge meter, difficulty tiers"
r=$(timeout 90 target/release/pixbots --packets --wave --fire --enemies 3 --shot /tmp/validate_shots/packets.ppm --seconds 5 --warmup 300 --mute 2>&1)
echo "$r" | grep -q "\[packets\] [1-9][0-9]* weapon mount" && echo "$r" | grep -q "err=0" && ok "packet-driven fight renders" || bad "packets run: $(echo "$r" | grep -E "packets|error|panick" | head -3)"
sd=$(convert /tmp/validate_shots/packets.ppm -crop 280x45+500+603 -colorspace Gray -format "%[fx:standard_deviation]" info: 2>/dev/null)
awk "BEGIN{exit !($sd > 0.05)}" && ok "charge meter drawn (stddev $sd)" || bad "charge meter blank (stddev $sd)"
tot() { timeout 30 target/release/pixbots --packets --difficulty "$1" --seconds 1 --warmup 2 --mute 2>&1 | grep "full damage" | sed -E 's/.*full damage ([0-9]+) per volley/\1/' | paste -sd+ | bc; }
m=$(tot medium); sp=$(tot spicy-medium)
[ -n "$m" ] && [ -n "$sp" ] && [ "$sp" -gt "$m" ] && ok "spicy enemies hit harder (volley damage $m -> $sp)" || bad "spicy is not stronger ($m vs $sp)"
for d in easy medium spicy-medium hard spicy-hard why; do
  timeout 30 target/release/pixbots --difficulty $d --seconds 1 --warmup 2 --mute >/dev/null 2>&1 && ok "difficulty $d accepted" || bad "difficulty $d rejected"
done
step "10 Major Tom provoked (hostile, swats, thrown bots)"
r=$(timeout 90 target/release/pixbots --cat-angry --wave --enemies 3 --seconds 14 --no-vsync --warmup 10 --mute 2>&1)
echo "$r" | grep -qE "\[cat\] (swat|slam)" && ok "a hostile cat attacks (swat or slam)" || bad "no swat: $(echo "$r" | grep -E "cat|panick|error" | head -3)"
echo "$r" | grep -qE "panicked|ERROR" && bad "panic in the cat run" || ok "no panic"
echo "$r" | grep -q "\[cat\] pounce" && echo "$r" | grep -q "\[cat\] slam" && ok "a hostile cat pounces and slams" || bad "no pounce or slam: $(echo "$r" | grep -E "cat" | head -3)"
step "11 characters (the makers' reps, Frank, Major Tom on the plain stage)"
for k in 0 1 2 3 4 5 6 7 8 9 10; do
  r=$(timeout 60 target/release/pixbots --lineup $k --orbit 0.35 --shot /tmp/validate_shots/char$k.ppm --warmup 4 --seconds 2 --mute 2>&1 | grep "\[shot\]" | tail -1)
  sd=$(convert /tmp/validate_shots/char$k.ppm -crop 520x699+423+0 -colorspace Gray -format "%[fx:standard_deviation]" info: 2>/dev/null)
  if echo "$r" | grep -q "err=0" && awk "BEGIN{exit !($sd > 0.03)}"; then ok "character $k renders (stddev $sd)"; else bad "character $k ($r, stddev $sd)"; fi
done
# every story cinematic (30 beats: 22 hand-written scenes and the 8 reps' 24 scene files) plays to a shot without a GL or parse error
nscene=0; badscene=0
for f in config/cutscenes/story_*.json config/cutscenes/rep_*_*.json; do
  nscene=$((nscene+1))
  timeout 60 target/release/pixbots --cutscene "$f" --cutscene-at 6 --shot /tmp/validate_shots/scene.ppm --warmup 3 --mute 2>&1 | grep -q "err=0" || { badscene=$((badscene+1)); echo "   scene failed: $f"; }
done
[ "$badscene" = 0 ] && ok "all $nscene story scenes render" || bad "$badscene of $nscene story scenes failed"
# every figure of the story's cast (the kids, parents, inspectors, Silas, the Trainer, the radio) renders on the plain stage
ncast=0; badcast=0
for id in silas arthur beatrice grog leo luna rudy professor zane chloe vance maya declan jin sammy rex hrothgar dan evan parent_a parent_b inspector_a inspector_b cosplayer coach preppy band influencer tiny trainer radio; do
  ncast=$((ncast+1))
  timeout 60 target/release/pixbots --lineup kid:$id --orbit 0.3 --shot /tmp/validate_shots/cast_$id.ppm --warmup 3 --seconds 1 --mute 2>&1 | grep -q "err=0" || { badcast=$((badcast+1)); echo "   cast figure failed: $id"; }
done
[ "$badcast" = 0 ] && ok "all $ncast cast figures render" || bad "$badcast of $ncast cast figures failed"
# every shot model (ten synergies, the bomb, and mixes) renders side-on
timeout 60 target/release/pixbots --lineup shots --shot /tmp/validate_shots/shots.ppm --warmup 4 --seconds 1 --mute 2>&1 | grep -q "err=0" && sd=$(convert /tmp/validate_shots/shots.ppm -colorspace Gray -format "%[fx:standard_deviation]" info: 2>/dev/null) && awk "BEGIN{exit !($sd > 0.01)}" && ok "the shot models render (stddev $sd)" || bad "shot model gallery"
timeout 60 target/release/pixbots --cutscene config/cutscenes/reps_lineup.json --cutscene-at 2 --shot /tmp/validate_shots/reps_scene.ppm --warmup 5 --mute 2>&1 | grep -q "err=0" && ok "the reps work as cutscene actors" || bad "reps lineup cutscene"
step "12 body kits (one per maker, smooth shells over the voxel bot)"
for k in aegis farsight velocity keeneye prime shadow gridwork heartwood; do
  r=$(timeout 60 target/release/pixbots --kit $k --garage --garage-u 0 --orbit 3.7 --shot /tmp/validate_shots/kit_$k.ppm --warmup 6 --seconds 2 --mute 2>&1 | grep "\[shot\]" | tail -1)
  sd=$(convert /tmp/validate_shots/kit_$k.ppm -crop 420x320+473+120 -colorspace Gray -format "%[fx:standard_deviation]" info: 2>/dev/null)
  if echo "$r" | grep -q "err=0" && awk "BEGIN{exit !($sd > 0.05)}"; then ok "kit $k renders (stddev $sd)"; else bad "kit $k ($r, stddev $sd)"; fi
done
# the garage picker (K) saves the choice to <data>/kit.txt and the next run wears it: a saved kit changes the bot, a bogus one is ignored
mkdir -p /tmp/validate_kit; echo heartwood > /tmp/validate_kit/kit.txt
PIXBOTS3D_DATA=/tmp/validate_kit timeout 60 target/release/pixbots --garage --garage-u 0 --orbit 3.7 --shot /tmp/validate_shots/kit_saved.ppm --warmup 6 --seconds 2 --mute 2>&1 | grep -q "err=0" || bad "saved kit run"
echo bogus > /tmp/validate_kit/kit.txt
PIXBOTS3D_DATA=/tmp/validate_kit timeout 60 target/release/pixbots --garage --garage-u 0 --orbit 3.7 --shot /tmp/validate_shots/kit_bogus.ppm --warmup 6 --seconds 2 --mute 2>&1 | grep -q "err=0" || bad "bogus saved kit run"
d=$(compare -metric RMSE /tmp/validate_shots/kit_saved.ppm /tmp/validate_shots/kit_bogus.ppm null: 2>&1 | sed -E 's/.*\(([0-9.]+)\).*/\1/')
awk "BEGIN{exit !(${d:-0} > 0.003)}" && ok "a saved body kit is worn on the next run, a bogus one ignored (diff $d)" || bad "saved kit not applied (diff $d)"
# the K key itself, by script: three presses land on the third kit in the cycle (Velocity) and it is saved
rm -f /tmp/validate_kit/kit.txt
r=$(PIXBOTS3D_DATA=/tmp/validate_kit timeout 60 target/release/pixbots --garage-script "kit; kit; kit" --garage-u 0 --shot /tmp/validate_shots/kit_keys.ppm --warmup 6 --seconds 2 --mute 2>&1)
[ "$(cat /tmp/validate_kit/kit.txt 2>/dev/null)" = "velocity" ] && echo "$r" | grep -q "\[kit\]" && ok "K cycles the kit three times to Velocity and saves it" || bad "K key: saved '$(cat /tmp/validate_kit/kit.txt 2>/dev/null)'"
# pieces mix and match: a torso from one maker and a head from another are saved per slot and worn
rm -f /tmp/validate_kit/kit.txt
PIXBOTS3D_DATA=/tmp/validate_kit timeout 60 target/release/pixbots --garage-script "kit torso; kit torso; kit head; kit head; kit head" --garage-u 0 --orbit 3.7 --shot /tmp/validate_shots/kit_mixed.ppm --warmup 6 --seconds 2 --mute >/dev/null 2>&1
[ "$(cat /tmp/validate_kit/kit.txt 2>/dev/null)" = "torso=farsight,head=velocity" ] && ok "kit pieces mix and match per slot and are saved (torso Farsight, head Velocity)" || bad "mixed kits: saved '$(cat /tmp/validate_kit/kit.txt 2>/dev/null)'"
echo "torso=aegis,head=heartwood" > /tmp/validate_kit/kit.txt
PIXBOTS3D_DATA=/tmp/validate_kit timeout 60 target/release/pixbots --garage --garage-u 0 --orbit 3.7 --shot /tmp/validate_shots/kit_mixed2.ppm --warmup 6 --seconds 2 --mute 2>&1 | grep -q "err=0" && ok "a saved mixed kit set renders" || bad "mixed set render"
rm -rf /tmp/validate_kit
timeout 60 target/release/pixbots --kit nosuchkit --garage --garage-u 0 --shot /tmp/validate_shots/kit_none.ppm --warmup 4 --seconds 2 --mute 2>&1 | grep -q "err=0" && ok "an unknown kit name leaves the bot bare, no crash" || bad "unknown kit name"
r=$(timeout 90 target/release/pixbots --kit prime --enemy-kit aegis --wave --fire --enemies 6 --shot /tmp/validate_shots/kit_fight.ppm --seconds 5 --warmup 200 --mute 2>&1 | grep "\[shot\]" | tail -1)
echo "$r" | grep -q "err=0" && ok "a kitted fight renders" || bad "kitted fight ($r)"
# the paint shop: shut before wave 20 (nothing bought, nothing saved), open with --paint-shop; a Quick Paint spends money, is saved and recolours the bot
mkdir -p /tmp/validate_paint; rm -f /tmp/validate_paint/paint.txt
r=$(PIXBOTS3D_DATA=/tmp/validate_paint timeout 60 target/release/pixbots --money 500 --garage-script "quickpaint; paint main" --garage-u 0 --orbit 3.7 --shot /tmp/validate_shots/paint_closed.ppm --warmup 6 --seconds 2 --mute 2>&1)
echo "$r" | grep -q "OPENS AT WAVE 20" && [ ! -f /tmp/validate_paint/paint.txt ] && ok "the paint shop is shut before wave 20 and spends nothing" || bad "paint shop open too early"
PIXBOTS3D_DATA=/tmp/validate_paint timeout 60 target/release/pixbots --money 500 --paint-shop --garage-script "quickpaint" --garage-u 0 --orbit 3.7 --shot /tmp/validate_shots/paint_open.ppm --warmup 6 --seconds 2 --mute 2>&1 | grep -q "err=0" || bad "paint run"
grep -q "^money 320" /tmp/validate_paint/paint.txt && grep -q "^scheme olive,sand,ink" /tmp/validate_paint/paint.txt && ok "Quick Paint bought the Farsight livery (180), saved the scheme and the wallet" || bad "paint save: $(tr '\n' ' ' < /tmp/validate_paint/paint.txt 2>/dev/null)"
d=$(compare -metric RMSE /tmp/validate_shots/paint_closed.ppm /tmp/validate_shots/paint_open.ppm null: 2>&1 | sed -E 's/.*\(([0-9.]+)\).*/\1/')
awk "BEGIN{exit !(${d:-0} > 0.01)}" && ok "a painted bot looks different from grey primer (diff $d)" || bad "paint changed nothing (diff $d)"
rm -rf /tmp/validate_paint
# companion drones: the six models render (the lineup), and a fight with all six flying renders and logs them; no drones = no drone layer
r=$(timeout 60 target/release/pixbots --lineup drones --shot /tmp/validate_shots/drones_lineup.ppm --warmup 4 --seconds 1 --mute 2>&1 | grep "\[shot\]" | tail -1)
sd=$(convert /tmp/validate_shots/drones_lineup.ppm -colorspace Gray -format "%[fx:standard_deviation]" info: 2>/dev/null)
echo "$r" | grep -q "err=0" && awk "BEGIN{exit !(${sd:-0} > 0.01)}" && ok "the six drone models render (stddev $sd)" || bad "drone lineup ($r, stddev $sd)"
r=$(timeout 90 target/release/pixbots --drones all --wave --enemies 4 --fire --shot /tmp/validate_shots/drones_fight.ppm --seconds 6 --warmup 300 --mute 2>&1)
echo "$r" | grep -q "\[drones\] QUAD-ROTOR, HOVER ORB, SPIDER, FLYER, RECON PLANE, CHINOOK" && echo "$r" | grep "\[shot\]" | tail -1 | grep -q "err=0" && ok "a fight with all six drones renders" || bad "drone fight"
# a build with two Drone Bay tiles flies two drones (the bay's class, rarity sets strength); the starter has none
r=$(timeout 60 target/release/pixbots --build config/builds/baytest.json --seconds 2 --warmup 10 --mute 2>&1)
echo "$r" | grep -q "2 from the build's Drone Bay tiles: CHINOOK x2.00, QUAD-ROTOR x1.25" && ok "Drone Bay tiles fly their drones" || bad "drone bays ($(echo "$r" | grep drones))"
# B opens a bay's own hex field in the garage (its plates replace the bot's) and renders
r=$(PIXBOTS3D_DATA=/tmp/validate_bay timeout 90 target/release/pixbots --build config/builds/baytest.json --garage-script "drone pack 0 0; flow on" --garage-u 1 --warmup 20 --shot /tmp/validate_shots/drone_field.ppm --seconds 2 --mute 2>&1)
echo "$r" | grep -q "drone field open" && echo "$r" | grep "\[shot\]" | tail -1 | grep -q "err=0" && ok "a drone bay's own hex field opens in the garage" || bad "drone field ($(echo "$r" | grep -i "garage\|error" | head -2))"
# auto-fill: with the starter's amplifiers lifted, U/J lays reflectors and amplifiers from the haul and the weapons make more
r=$(PIXBOTS3D_DATA=/tmp/validate_af timeout 100 target/release/pixbots --build starter --garage-script "remove torso 1 0; remove torso -1 0; remove larm -1 0; remove larm -2 0; remove larm -3 0; grant Amplifier 1 40; grant Reflector 0 8; autofillall; flow on" --garage-u 1 --garage-cursor 0,-202 --warmup 20 --shot /tmp/validate_shots/autofill.ppm --seconds 2 --mute 2>&1)
echo "$r" | grep -q "auto-filled: [0-9]* tiles" && echo "$r" | grep "\[shot\]" | tail -1 | grep -q "err=0" && ok "auto-fill lays routes from the haul ($(echo "$r" | grep -o 'auto-filled: [^,]*, [0-9]* to [0-9]*'))" || bad "auto-fill ($(echo "$r" | grep -i "garage\]" | tail -2))"
# rebuild (H): lifts the routing pieces and lays them again from scratch with the haul; never worse
r=$(PIXBOTS3D_DATA=/tmp/validate_rb timeout 100 target/release/pixbots --build starter --garage-script "grant Amplifier 1 40; grant Reflector 0 8; rebuildall; flow on" --garage-u 1 --garage-cursor 0,-202 --warmup 20 --shot /tmp/validate_shots/rebuild.ppm --seconds 2 --mute 2>&1)
echo "$r" | grep -q "rebuilt [0-9]* part" && echo "$r" | grep "\[shot\]" | tail -1 | grep -q "err=0" && ok "rebuild routes the bot from scratch ($(echo "$r" | grep -o 'rebuilt [^,]*: [0-9]* to [0-9]*'))" || bad "rebuild ($(echo "$r" | grep -i "garage\]" | tail -2))"
# enemies from real grids: at wave 60 the same designs are routed again with stock, so their volleys are bigger
r=$(timeout 90 target/release/pixbots --enemy-wave 60 --enemies 3 --seconds 2 --warmup 20 --mute 2>&1)
g=$(echo "$r" | grep "gunner: .* packet" | head -1 | sed -E 's/.*full damage ([0-9]+).*/\1/')
[ "${g:-0}" -gt 400 ] && ok "late enemies are routed with stock (gunner volley $g at wave 60, 130 as authored)" || bad "enemy wave scaling (gunner volley ${g:-none})"
# share codes: a build's code loads back in a fresh run, with its energy worked out again
c=$(timeout 30 target/release/pixbots --share --seconds 1 --warmup 1 --mute 2>&1 | grep "^\[share\] PXB1" | head -1 | sed 's/\[share\] //')
r=$(timeout 30 target/release/pixbots --build "$c" --seconds 1 --warmup 1 --mute 2>&1)
echo "$r" | grep -q "code read: 7 part" && ok "a share code (${#c} characters) loads back" || bad "share code ($(echo "$r" | grep share | head -1))"
# capture rings: wave 2 has one, the run renders with it, and --no-zones removes it
r=$(timeout 60 target/release/pixbots --wave --start-wave 2 --free 0.0,1.1,420 --seconds 3 --warmup 40 --mute --shot /tmp/validate_shots/zone_on.ppm 2>&1)
r2=$(timeout 60 target/release/pixbots --wave --start-wave 2 --no-zones --free 0.0,1.1,420 --seconds 3 --warmup 40 --mute --shot /tmp/validate_shots/zone_off.ppm 2>&1)
if echo "$r" | grep "\[shot\]" | tail -1 | grep -q "err=0" && ! cmp -s /tmp/validate_shots/zone_on.ppm /tmp/validate_shots/zone_off.ppm; then ok "a capture ring is drawn at wave 2 (and --no-zones removes it)"; else bad "capture ring render"; fi
# extraction: wave 7 is an extraction wave; with the countdown cut short the marker appears (the shot differs from wave 6, which has none)
r=$(timeout 60 target/release/pixbots --wave --start-wave 7 --extract-in 0.2 --free 0.0,1.1,420 --seconds 5 --warmup 400 --mute --shot /tmp/validate_shots/ext_on.ppm 2>&1)
r2=$(timeout 60 target/release/pixbots --wave --start-wave 6 --extract-in 0.2 --free 0.0,1.1,420 --seconds 5 --warmup 400 --mute --shot /tmp/validate_shots/ext_off.ppm 2>&1)
if echo "$r" | grep "\[shot\]" | tail -1 | grep -q "err=0" && ! cmp -s /tmp/validate_shots/ext_on.ppm /tmp/validate_shots/ext_off.ppm; then ok "an extraction marker is drawn on wave 7 and not on wave 6"; else bad "extraction render"; fi
# ground vents: wave 5 has one (warning ring drawn), wave 4 none
r=$(timeout 60 target/release/pixbots --wave --start-wave 5 --enemies 0 --vent-in 0.1 --free 0.0,1.1,420 --seconds 2 --warmup 60 --mute --shot /tmp/validate_shots/vent_on.ppm 2>&1)
r2=$(timeout 60 target/release/pixbots --wave --start-wave 4 --enemies 0 --vent-in 0.1 --free 0.0,1.1,420 --seconds 2 --warmup 60 --mute --shot /tmp/validate_shots/vent_off.ppm 2>&1)
if echo "$r" | grep "\[shot\]" | tail -1 | grep -q "err=0" && ! cmp -s /tmp/validate_shots/vent_on.ppm /tmp/validate_shots/vent_off.ppm; then ok "a ground vent is drawn on wave 5 and not on wave 4"; else bad "vent render"; fi
# oil slicks and unexploded shells: wave 8 has both, wave 5 neither
r=$(timeout 60 target/release/pixbots --wave --start-wave 8 --enemies 0 --vent-in 500 --free 0.0,1.1,420 --seconds 2 --warmup 60 --mute --shot /tmp/validate_shots/gnd_on.ppm 2>&1)
r2=$(timeout 60 target/release/pixbots --wave --start-wave 5 --enemies 0 --vent-in 500 --no-zones --free 0.0,1.1,420 --seconds 2 --warmup 60 --mute --shot /tmp/validate_shots/gnd_off.ppm 2>&1)
if echo "$r" | grep "\[shot\]" | tail -1 | grep -q "err=0" && ! cmp -s /tmp/validate_shots/gnd_on.ppm /tmp/validate_shots/gnd_off.ppm; then ok "oil slicks and shells are drawn at wave 8 (and --no-zones removes them)"; else bad "ground hazard render"; fi
# test range: the starter deals damage to the dummy, the all-Mythic testbed far more, and the same build gives the same number twice
a=$(timeout 60 target/release/pixbots --build starter --range --seconds 1 --warmup 1 --mute 2>&1 | grep "\[range\]")
a2=$(timeout 60 target/release/pixbots --build starter --range --seconds 1 --warmup 1 --mute 2>&1 | grep "\[range\]")
t=$(timeout 60 target/release/pixbots --build testbed --range --seconds 1 --warmup 1 --mute 2>&1 | grep "\[range\]")
da=$(echo "$a" | sed 's/.*: \([0-9,]*\) damage per second.*/\1/' | tr -d ,); dt=$(echo "$t" | sed 's/.*: \([0-9,]*\) damage per second.*/\1/' | tr -d ,)
if [ -n "$da" ] && [ "$da" -gt 0 ] && [ "$dt" -gt "$da" ] && [ "$a" = "$a2" ]; then ok "test range: starter $da/s, testbed $dt/s, repeatable"; else bad "test range ('$a' / '$t')"; fi
# element flight: vampiric seeks, pierce passes through bots, the default build has the seeking giant and the piercing machine gun
if cargo test --release -q -p pixbots_sim -- vampiric_shot pierce_shot flight:: 2>&1 | grep -q "test result: ok" && cargo test --release -q -p pixbots_build -- default_build_has_a_giant 2>&1 | grep -q "test result: ok. 1 passed"; then ok "element flight (seek, pierce, drag, lob, swirl) and the default build's two arms"; else bad "element flight"; fi
# accumulators: a mount beside one can charge 2x to 64x, which banks volleys into one bigger blast
if cargo test --release -q -p pixbots_build -- charge_tests 2>&1 | grep -qE "test result: ok\. ([4-9]|[1-9][0-9]) passed"; then ok "accumulator charge (2x to 64x by rarity), blast size and rate, save and load"; else bad "accumulator charge"; fi
# sound from G: twenty procedural effects, the procedural composer (garage, combat, boss, seven table voices, symphonic layers), the mixer rules, the music director
if cargo test --release -q -p pixbots_audio 2>&1 | grep -q "test result: ok. 13 passed" && cargo test --release -q -p pixbots_app -- audio:: 2>&1 | grep -q "test result: ok"; then ok "sound (G's effects and music ported, mixer rules, background music renders)"; else bad "sound"; fi
# nothing reads the Pixbots-G folder: the tests and the enemy roster work with an empty HOME
if HOME=/tmp/validate_emptyhome CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}" RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}" cargo test --release -q -p pixbots_build 2>&1 | grep -q "test result: ok"; then ok "self-contained: builds and enemies load without the G folder"; else bad "self-contained (something still reads the G folder)"; fi
# smart enemy AI phase 1: sight lines, hearing, memory, chase, search, patrol
if cargo test --release -q -p pixbots_sim -- brain:: smart_enemy 2>&1 | grep -q "test result: ok. 6 passed"; then ok "enemy sight, memory, search (a wall hides you, they chase the last place, search, then patrol)"; else bad "enemy sight / memory / search"; fi
# MechWarrior-style fire groups: six groups per weapon, the group keys and single / chain / all fire in the sim, the garage panel
if cargo test --release -q -p pixbots_sim -- the_trigger_fires chain_fire_fires 2>&1 | grep -q "test result: ok. 2 passed" && cargo test --release -q -p pixbots_build -- fire_groups testbed:: 2>&1 | grep -q "test result: ok" && timeout 60 target/release/pixbots --build heartwood_testbed --garage --garage-u 1 --groups --warmup 5 --shot /tmp/validate_shots/groups.ppm 2>&1 | grep "\[shot\]" | tail -1 | grep -q "err=0"; then ok "fire groups (six groups, [ ] and backslash, single / chain / all, the garage panel)"; else bad "fire groups"; fi
# generated components and the parts browser: each maker shapes its hex field, the plumbing stays, a part can be fitted and undone
if cargo test --release -q -p pixbots_build -- partgen:: library:: catalog:: 2>&1 | grep -qE "test result: ok\. (1[5-9]|[2-9][0-9]) passed" && timeout 60 target/release/pixbots --build starter --garage --garage-u 1 --parts --warmup 5 --shot /tmp/validate_shots/parts.ppm 2>&1 | grep "\[shot\]" | tail -1 | grep -q "err=0"; then ok "generated parts (eight maker patterns, plumbing kept) and the parts browser"; else bad "generated parts / parts browser"; fi
# new game: the title, one maker screen (Tab picks the bot), then the garage with the maker's tile in the haul
ngdata=$(mktemp -d)  # a throwaway data folder: the flow saves its pick, kit and livery, and a check must not touch the player's own
r=$(PIXBOTS3D_DATA=$ngdata timeout 90 target/release/pixbots --new-game-keys "enter,down,tab,enter" --warmup 20 --shot /tmp/validate_shots/newgame.ppm 2>&1)
if echo "$r" | grep -q "\[newgame\] SHADOW SYSTEMS / THE SIEGE" && echo "$r" | grep "\[shot\]" | tail -1 | grep -q "err=0"; then ok "new game flow: title, one maker screen with the bot toggle, start (four keys)"; else bad "new game flow"; fi
for st in "" maker build; do PIXBOTS3D_DATA=$ngdata timeout 60 target/release/pixbots --new-game-at "${st:-title}" --warmup 20 --shot /tmp/validate_shots/ng_${st:-title}.ppm 2>&1 | grep "\[shot\]" | tail -1 | grep -q "err=0" || { bad "new game screen ${st:-title}"; }; done
# the Heartwood testbed: all Mythic, looped arms (lightning left, nuclear right), four missile racks, big shields; it loads and draws
if cargo test --release -q -p pixbots_build -- testbed:: 2>&1 | grep -q "test result: ok. 5 passed" && timeout 90 target/release/pixbots --build heartwood_testbed --kit heartwood --wave --warmup 30 --shot /tmp/validate_shots/testbed.ppm 2>&1 | grep "\[shot\]" | tail -1 | grep -q "err=0"; then ok "the Heartwood testbed (all Mythic, looped arms, missiles, shields) builds, behaves and draws"; else bad "heartwood testbed"; fi
# fire groups: a mount fires only while its group's button is held, groups save, load and show on the HUD
if cargo test --release -q -p pixbots_sim -- the_trigger_fires_the_active_group mounts_left_in_group 2>&1 | grep -q "test result: ok. 2 passed" && cargo test --release -q -p pixbots_build -- a_mounts_fire_group 2>&1 | grep -q "test result: ok. 1 passed"; then ok "fire groups (route, save and load, default hash unchanged)"; else bad "fire groups"; fi
# part codes: one part of a bot grafted into another
pc=$(timeout 30 target/release/pixbots --build mythic --share --seconds 1 --warmup 1 --mute 2>&1 | grep "^\[share\] part Head" | awk '{print $4}')
r=$(timeout 30 target/release/pixbots --graft "$pc" --seconds 1 --warmup 1 --mute 2>&1)
echo "$r" | grep -q "grafted Head" && ok "a part code (${#pc} characters) grafts into another bot" || bad "part code graft ($(echo "$r" | grep share | head -1))"
r=$(timeout 60 target/release/pixbots --seconds 2 --warmup 10 --mute 2>&1)
echo "$r" | grep -q "Drone Bay tiles" && bad "the starter build should fly no drones" || ok "no bay, no drone"
step "13 shop shelves (one bay per maker, stock level you can see, the rep scene follows the bay)"
for lv in 0 1; do
  r=$(timeout 60 target/release/pixbots --room shop --shelves --stock "aegis=$lv,farsight=$lv,shadow=$lv,velocity=$lv" --wave --free 0.0,0.22,800 --shot /tmp/validate_shots/shelves_$lv.ppm --warmup 8 --seconds 2 --mute 2>&1 | grep "\[shot\]" | tail -1)
  echo "$r" | grep -q "err=0" && ok "shelves at stock $lv render" || bad "shelves at stock $lv ($r)"
done
# a full bay puts visibly more on the wall than a bare one: the two images differ
d=$(compare -metric RMSE /tmp/validate_shots/shelves_0.ppm /tmp/validate_shots/shelves_1.ppm null: 2>&1 | sed -E 's/.*\(([0-9.]+)\).*/\1/')
awk "BEGIN{exit !(${d:-0} > 0.005)}" && ok "a full bay looks different from a bare one (diff $d)" || bad "stock level does not show (diff $d)"
# the bays are the default in the shop room: the same view with --no-shelves (the old plain shelving) is different, and the eighth maker's bay (left wall) fills from 0 to 1
timeout 60 target/release/pixbots --room shop --wave --free -1.5708,0.2,900 --shot /tmp/validate_shots/shop_default.ppm --warmup 8 --seconds 2 --mute 2>&1 | grep -q "err=0" || bad "default shop room"
timeout 60 target/release/pixbots --room shop --no-shelves --wave --free -1.5708,0.2,900 --shot /tmp/validate_shots/shop_plain.ppm --warmup 8 --seconds 2 --mute 2>&1 | grep -q "err=0" || bad "plain shop room"
d=$(compare -metric RMSE /tmp/validate_shots/shop_default.ppm /tmp/validate_shots/shop_plain.ppm null: 2>&1 | sed -E 's/.*\(([0-9.]+)\).*/\1/')
awk "BEGIN{exit !(${d:-0} > 0.02)}" && ok "the shop room has the vendors' bays by default (diff $d from --no-shelves)" || bad "the bays are not the default (diff $d)"
for lv in 0 1; do
  timeout 60 target/release/pixbots --room shop --stock "heartwood=$lv,gridwork=$lv,prime=$lv,keeneye=$lv" --wave --free -1.5708,0.2,900 --shot /tmp/validate_shots/hw_$lv.ppm --warmup 8 --seconds 2 --mute 2>&1 | grep -q "err=0" || bad "heartwood bay at $lv"
done
d=$(compare -metric RMSE /tmp/validate_shots/hw_0.ppm /tmp/validate_shots/hw_1.ppm null: 2>&1 | sed -E 's/.*\(([0-9.]+)\).*/\1/')
awk "BEGIN{exit !(${d:-0} > 0.005)}" && ok "the left wall's bays (Keeneye, Prime, Gridwork, Heartwood) show their stock (diff $d)" || bad "left-wall bays do not show stock (diff $d)"
timeout 60 target/release/pixbots --room shop --shelves --stock "nobody=1" --wave --shot /tmp/validate_shots/shelves_bad.ppm --warmup 4 --seconds 2 --mute 2>&1 | grep -q "err=0" && ok "a bad --stock spec is reported, not fatal" || bad "bad stock spec"
step "14 session log (P1.1)"
n=$(cargo test --release -p pixbots_app telemetry 2>&1 | grep -oE "[0-9]+ passed" | head -1 | cut -d' ' -f1)
[ "${n:-0}" -ge 8 ] && ok "telemetry tests ($n passed)" || bad "telemetry tests (${n:-0} passed)"
r=$(python3 -I tools/session_report.py tools/fixtures/session_sample.jsonl)
echo "$r" | grep -q "fight .*55.0%" && echo "$r" | grep -q "median 55 s" && echo "$r" | grep -q "first shot: 65 s" && ok "session report on the fixture" || bad "session report ($r)"
rm -rf /tmp/validate_tel; PIXBOTS3D_DATA=/tmp/validate_tel timeout 60 target/release/pixbots --wave --shot /tmp/validate_shots/tel.ppm --warmup 5 --seconds 2 --mute >/dev/null 2>&1
[ ! -d /tmp/validate_tel/sessions ] && ok "screenshot and timed runs write no session log" || bad "a timed run wrote a session log"
step "15 weapons screen"
n=$(cargo test --release -p pixbots_app weapons 2>&1 | grep -oE "[0-9]+ passed" | head -1 | cut -d' ' -f1)
[ "${n:-0}" -ge 5 ] && ok "weapons screen tests ($n passed)" || bad "weapons screen tests (${n:-0} passed)"
r=$(timeout 90 target/release/pixbots --garage --weapons --garage-script "pattern larm -4 0; aim larm -4 0" --shot /tmp/validate_shots/weapons.ppm --warmup 30 --seconds 3 --mute 2>&1)
r2=$(timeout 90 target/release/pixbots --garage --garage-script "pattern larm -4 0; aim larm -4 0" --shot /tmp/validate_shots/weapons_off.ppm --warmup 30 --seconds 3 --mute 2>&1)
if echo "$r" | grep "\[shot\]" | tail -1 | grep -q "err=0" && ! cmp -s /tmp/validate_shots/weapons.ppm /tmp/validate_shots/weapons_off.ppm; then ok "the weapons screen renders and differs from the plain garage"; else bad "weapons screen render"; fi
r=$(timeout 90 target/release/pixbots --build mythic --garage --weapons --dial 1 --shot /tmp/validate_shots/dial.ppm --warmup 30 --seconds 3 --mute 2>&1)
echo "$r" | grep "\\[shot\\]" | tail -1 | grep -q "err=0" && ! cmp -s /tmp/validate_shots/dial.ppm /tmp/validate_shots/racks.ppm && ok "the aim dial renders" || bad "aim dial render"
n=$(cargo test --release -p pixbots_sim each_fire_group_keeps 2>&1 | grep -oE "[0-9]+ passed" | head -1 | cut -d' ' -f1)
[ "${n:-0}" -ge 1 ] && ok "each fire group keeps its own mode" || bad "per-group fire modes"
step "17 continuous waves"
n=$(cargo test --release -p pixbots_sim continuous 2>&1 | grep -oE "[0-9]+ passed" | head -1 | cut -d' ' -f1)
m=$(cargo test --release -p pixbots_sim exit 2>&1 | grep -oE "[0-9]+ passed" | head -1 | cut -d' ' -f1)
[ "${n:-0}" -ge 2 ] && [ "${m:-0}" -ge 2 ] && ok "continuous wave tests ($n continuous, $m exit)" || bad "continuous wave tests ($n, $m)"
rm -rf /tmp/validate_cont; PIXBOTS3D_DATA=/tmp/validate_cont timeout -s KILL 45 target/release/pixbots --wave --enemies 1 --fire --mute >/dev/null 2>&1
w=$(grep -c '"ev":"wave_start"' /tmp/validate_cont/sessions/*.jsonl 2>/dev/null); g=$(grep -c '"enter":"garage"' /tmp/validate_cont/sessions/*.jsonl 2>/dev/null)
[ "${w:-0}" -ge 2 ] && [ "${g:-0}" -eq 0 ] && ok "a real run goes from wave to wave with no garage ($w waves)" || bad "continuous run ($w waves, $g garage)"
step "18 seekers, lightning, radial, story"
n=$(cargo test --release -p pixbots_sim lightning 2>&1 | grep -oE "[0-9]+ passed" | head -1 | cut -d' ' -f1)
m=$(cargo test --release -p pixbots_sim -- radial_burst backwards nuclear_blast 2>&1 | grep -oE "[0-9]+ passed" | head -1 | cut -d' ' -f1)
[ "${n:-0}" -ge 2 ] && [ "${m:-0}" -ge 3 ] && ok "lightning ($n), radial, backward seeker and nuke tests ($m)" || bad "weapon behaviour tests ($n, $m)"
rm -rf /tmp/validate_story; PIXBOTS3D_DATA=/tmp/validate_story timeout -s KILL 25 stdbuf -oL target/release/pixbots --wave --start-wave 5 --loot-demo --enemies 4 --mute > /tmp/validate_story.log 2>&1
grep -q "\\[story\\] wave 5" /tmp/validate_story.log && ok "a story beat plays in the breather of continuous waves" || bad "story beat not delivered in the breather"
n=$(cargo test --release -p pixbots_sim wave_curve 2>&1 | grep -oE "[0-9]+ passed" | head -1 | cut -d' ' -f1)
m=$(cargo test --release -p pixbots_app cut_cam 2>&1 | grep -oE "[0-9]+ passed" | head -1 | cut -d' ' -f1)
[ "${n:-0}" -ge 1 ] && [ "${m:-0}" -ge 1 ] && ok "wave size curve and cutscene camera reset tests" || bad "wave curve ($n) or cutscene camera ($m)"
n=$(cargo test --release -p pixbots_app enemies:: 2>&1 | grep -oE "[0-9]+ passed" | head -1 | cut -d' ' -f1)
m=$(cargo test --release -p pixbots_build enemy_upgrades 2>&1 | grep -oE "[0-9]+ passed" | head -1 | cut -d' ' -f1)
[ "${n:-0}" -ge 3 ] && [ "${m:-0}" -ge 1 ] && ok "enemy grading and role kits ($n roster, $m schedule)" || bad "enemy grading ($n, $m)"
step "19 championships"
n=$(cargo test --release -p pixbots_tournament 2>&1 | grep -oE "[0-9]+ passed" | head -1 | cut -d' ' -f1)
m=$(cargo test --release -p pixbots_sim stands_the_enemies 2>&1 | grep -oE "[0-9]+ passed" | head -1 | cut -d' ' -f1)
k=$(cargo test --release -p pixbots_sim tournament_match 2>&1 | grep -oE "[0-9]+ passed" | head -1 | cut -d' ' -f1)
[ "${n:-0}" -ge 16 ] && [ "${m:-0}" -ge 1 ] && [ "${k:-0}" -ge 1 ] && ok "bracket ($n), match mode ($k) and stand-down ($m) tests" || bad "championship tests ($n, $k, $m)"
rm -rf /tmp/validate_champ; PIXBOTS3D_DATA=/tmp/validate_champ timeout -s KILL 200 stdbuf -oL target/release/pixbots --championship 1 --championship-auto --mute > /tmp/validate_champ.log 2>&1
grep -q "you placed" /tmp/validate_champ.log && grep -q "round 1: you against" /tmp/validate_champ.log && [ -s /tmp/validate_champ/tournament_last.txt ] && ok "a whole tournament plays from the board to the prize and the result is kept" || bad "championship run"
step "16 missile racks (seeking or area, overcharge)"
n=$(cargo test --release -p pixbots_build -p pixbots_sim -p pixbots_app rack 2>&1 | grep -oE "[0-9]+ passed" | awk '{s+=$1} END{print s+0}')
m=$(cargo test --release -p pixbots_sim seeking 2>&1 | grep -oE "[0-9]+ passed" | head -1 | cut -d' ' -f1)
[ "${n:-0}" -ge 3 ] && [ "${m:-0}" -ge 1 ] && ok "rack tests ($n rack, $m seeking passed)" || bad "rack tests ($n rack, ${m:-0} seeking)"
r=$(timeout 90 target/release/pixbots --build mythic --garage --weapons --shot /tmp/validate_shots/racks.ppm --warmup 30 --seconds 3 --mute 2>&1)
echo "$r" | grep "\[shot\]" | tail -1 | grep -q "err=0" && ok "the weapons screen renders with racks" || bad "racks screen render"
step "20 modtools: scenes, sheets, clips and enemy designs"
cargo build --release -p pixbots_tools >/dev/null 2>&1
target/release/pixbots_tools check . | tail -1 | grep -q " 0 error" && ok "pixbots_tools check passes on the game's data" || bad "pixbots_tools check"
n=$(cargo test --release -p pixbots_tools -p pixbots_build motion 2>&1 | grep -oE "[0-9]+ passed" | awk '{s+=$1} END{print s+0}')
m=$(cargo test --release -p pixbots_build enemydesign 2>&1 | grep -oE "[0-9]+ passed" | head -1 | cut -d' ' -f1)
[ "${n:-0}" -ge 3 ] && [ "${m:-0}" -ge 3 ] && ok "motion ($n) and procedural enemy ($m) tests" || bad "motion/enemydesign tests ($n, $m)"

step "21 mods, tables, figures, terrain, puzzles"
target/release/pixbots_tools check --mods . | tail -1 | grep -q " 0 problem" && ok "pixbots_tools check --mods passes" || bad "check --mods"
n=$(cargo test --release -p pixbots_build -- modfs modcheck tables figure terrainfile puzzle kitted 2>&1 | grep -oE "[0-9]+ passed" | awk '{s+=$1} END{print s+0}')
[ "${n:-0}" -ge 20 ] && ok "mod overlay, tables, figures, terrain files, puzzles and kitted parts tests ($n passed)" || bad "mod/table tests ($n)"
r=$(timeout 90 target/release/pixbots --puzzle 1 --garage --warmup 12 --shot /tmp/validate_shots/puzzle.ppm --mute 2>&1)
echo "$r" | grep -q "\[puzzle\] 1 of" && echo "$r" | grep "\[shot\]" | tail -1 | grep -q "err=0" && ok "a routing puzzle opens in the garage" || bad "puzzle screen"
r=$(timeout 90 target/release/pixbots --terrain-file config/terrain/sample_arena.json --build starter --garage --warmup 10 --shot /tmp/validate_shots/terrain.ppm --mute 2>&1)
echo "$r" | grep -q "\[terrain\] Sample arena" && ok "a hand-made table loads" || bad "terrain file"
timeout 60 target/release/pixbots --validate-mods >/dev/null 2>&1 && ok "--validate-mods runs" || bad "--validate-mods"
step "22 restored to play: tables by act, tournament rooms, wall ads, extraction, Frank's welcome (R1)"
n=$(cargo test --release -p pixbots_sim -- table_plan table_changes extraction_wave_in_continuous 2>&1 | grep -oE "[0-9]+ passed" | awk '{s+=$1} END{print s+0}')
m=$(cargo test --release -p pixbots_build -- stages_table wall_ads_soft_reveal 2>&1 | grep -oE "[0-9]+ passed" | awk '{s+=$1} END{print s+0}')
[ "${n:-0}" -ge 3 ] && [ "${m:-0}" -ge 2 ] && ok "table plan, extraction in continuous play, stages table and wall ad tests ($n sim, $m build)" || bad "R1 tests ($n sim, $m build)"
rm -rf /tmp/validate_frank; c=0
for k in 1 2; do PIXBOTS3D_DATA=/tmp/validate_frank timeout -s KILL 45 target/release/pixbots --build starter --story --garage --seconds 3 --mute 2>&1 | grep -q "the first garage: his welcome plays" && c=$((c+1)); done
[ "$c" -eq 1 ] && ok "Frank's welcome plays on the first garage of a save, and only once" || bad "Frank's welcome played $c times in two runs"
step "23 tools: throwaway saves, stamped and timed shots, scenarios, capture pages, the rule checker"
n=$(cargo test --release -p pixbots_app -- sandbox scenario 2>&1 | grep -oE "[0-9]+ passed" | awk '{s+=$1} END{print s+0}')
[ "${n:-0}" -ge 4 ] && ok "sandbox and scenario tests ($n passed)" || bad "sandbox/scenario tests ($n)"
python3 -I tools/contact_sheet.py --self-test >/dev/null && python3 -I tools/check_rules.py --self-test >/dev/null && ok "contact sheet and rule checker self-tests" || bad "tool self-tests"
python3 -I tools/licence_file.py 2>/dev/null | grep -q PASS && ok "every library we ship is in the licence file of the zips" || bad "licence file (tools/licence_file.py)"
before=$(stat -c %Y "$HOME/.local/share/pixbots3d/learned.json" 2>/dev/null || echo none)
r=$(env -u PIXBOTS3D_DATA tools/capture.sh --out /tmp/validate_capture --scenario "until fighting; shot start; kill; until wave 6; until fighting; shot next" -- --build starter --stage-plan --start-wave 5 2>&1)
echo "$r" | grep -q "s_01_next.ppm: .*wave 6, fighting, table industrial" && [ -s /tmp/validate_capture/sheet.png ] && ok "a scenario wins wave 5 and photographs wave 6 on the next table" || bad "scenario capture"
[ "$before" = "$(stat -c %Y "$HOME/.local/share/pixbots3d/learned.json" 2>/dev/null || echo none)" ] && ok "a test run leaves the player's save alone" || bad "a test run wrote to the player's save"

echo; echo "validate: $fail failed"; exit $fail
