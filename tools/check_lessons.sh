#!/usr/bin/env bash
# Play every Training lesson (config/training/lessons.json) by script and report which ones finish.
# Runs on a nested display (Xephyr :7 by default; DISPLAY_N to change), never on the desktop, and on a throwaway save (scenario runs).
# Usage: tools/check_lessons.sh [lesson-id ...]   (no ids: all of them). weakspots needs a person (aiming at a vehicle's weak spot).
# A busy or overheating machine (kidle_inject in top) slows the game enough to time a lesson out: rerun the failures when it is quiet.
set -u
cd "$(dirname "$0")/.."
BIN=target/release/pixbots
OUT=${OUT:-$(mktemp -d /tmp/pixbots-lessons.XXXXXX)}
N=${DISPLAY_N:-7}
started=0
if ! xdpyinfo -display ":$N" >/dev/null 2>&1; then
  Xephyr ":$N" -screen 1280x720 -nolisten tcp >/dev/null 2>&1 &
  started=1
  sleep 2
fi

# id | extra switches | scenario (what a player would do)
read -r -d '' PLAN <<'EOF'
walk||wait 1; hold forward; wait 30; release forward
torso||wait 1; hold turnlegsleft; wait 3; release turnlegsleft; wait 1
jets||wait 1; hold jumpjet; wait 4; release jumpjet; wait 1
shoot||wait 1; kill; wait 1
groups|--garage --garage-script "group leftarm -4 0"|wait 1; garage; wait 1; hold groupnext; wait 0.5; release groupnext; wait 1
modes||wait 1; hold firemode; wait 0.5; release firemode; wait 1
wave||wait 1; kill; until cleared; wait 1
garage|--garage --garage-script "grant Amplifier 0 3; select Amplifier 0; place torso -1 1; place torso 0 1; place torso 0 -1"|wait 1
energy|--garage --garage-script "grant Amplifier 0 3; select Amplifier 0; place torso -1 1"|wait 1
p1||wait 1; solve; wait 1
p2||wait 1; solve; wait 1
p3||wait 1; solve; wait 1
p4||wait 1; solve; wait 1
p5||wait 1; solve; wait 1
p6||wait 1; solve; wait 1
p7||wait 1; solve; wait 1
elements|--garage --garage-script "element leftarm -1 0"|wait 1
status||wait 1; autopilot; wait 40
weakspots||wait 1; autopilot; wait 30
smoke|--garage --garage-script "grant Smoke_Grenade 1; select Smoke_Grenade 1; place torso -1 1"|wait 1; garage; wait 1; hold smoke; wait 0.5; release smoke; wait 2
lance|--fx-demo lance --enemies 1|wait 1; garage; wait 3
loot||wait 1; hold forward; wait 12; release forward; wait 1
draft||wait 1; kill; until cleared; wait 1; draft 2; wait 1
warroom||wait 1; warroom; wait 1
EOF

pass=0; fail=0; failed=()
while IFS='|' read -r id extra sc; do
  [ -z "$id" ] && continue
  if [ $# -gt 0 ] && [[ ! " $* " == *" $id "* ]]; then continue; fi
  eval "args=($extra)"
  DISPLAY=":$N" timeout 240 "$BIN" --size 1280x720 --fixed-fps 30 --lesson "$id" "${args[@]}" --scenario "$sc; quit" --shot "$OUT/$id.ppm" > "$OUT/$id.log" 2>&1
  if grep -q "lesson $id done" "$OUT/$id.log"; then
    echo "PASS $id"; pass=$((pass+1))
  else
    echo "FAIL $id  (log: $OUT/$id.log)"; fail=$((fail+1)); failed+=("$id")
  fi
done <<< "$PLAN"
[ $started = 1 ] && pkill -x Xephyr
echo "lessons: $pass passed, $fail failed${failed[*]:+: ${failed[*]}}"
[ $fail = 0 ]
