#!/usr/bin/env python3 -I
"""Validate config/story/beats.json and that docs/STORY_BEATS.md is regenerated from it. Exit status = number of failures."""
import json, subprocess, sys
d = json.load(open("config/story/beats.json"))
fails = []
def check(ok, msg):
    if not ok:
        fails.append(msg); print("FAIL:", msg)
beats = d["beats"]
waves = [b["wave"] for b in beats]
check(waves == list(range(5, 151, 5)), f"beats must be exactly the multiples of 5 from 5 to 150, got {waves}")
check(len(set(waves)) == len(waves), "duplicate beat waves")
acts = d["acts"]
check([a["waves"] for a in acts] == [[1,25],[26,50],[51,75],[76,100],[101,125],[126,150]], "acts must be six blocks of 25 waves")
check([a["hint_level"] for a in acts] == sorted(a["hint_level"] for a in acts), "hint levels must not go down across acts")
chan = set(d["channels"])
for b in beats:
    w = b["wave"]; act = next(a for a in acts if a["waves"][0] <= w <= a["waves"][1])
    check(b["channel"] in chan, f"beat {w}: unknown channel {b['channel']}")
    check((b["tier"] == "full") == (w % 25 == 0), f"beat {w}: full cinematics exactly at act doors (multiples of 25)")
    check((b["channel"] == "cinematic") == (b["tier"] == "full"), f"beat {w}: channel cinematic iff tier full")
    check(b["max_seconds"] <= (40 if b["tier"] == "full" else 10), f"beat {w}: too long ({b['max_seconds']} s)")
    check(abs(b["hint_level"] - act["hint_level"]) <= 1, f"beat {w}: hint level {b['hint_level']} is too far from act level {act['hint_level']}")
    check(1 <= b["hint_level"] <= 6, f"beat {w}: hint level out of range")
    check(len(b["summary"]) > 20 and len(b["title"]) > 2, f"beat {w}: empty text")
    check(all(len(l) <= 120 for l in b.get("lines", [])), f"beat {w}: a line is too long to fit a sticky note")
    check(bool(b.get("arc_end")) == (w == 150), f"beat {w}: arc_end only at 150")
    # tone guard: nothing grim on screen, no hands in the suited world
    text = (b["summary"] + " " + " ".join(b.get("lines", []))).lower()
    for bad in ("blood", "corpse", "dies", "killed", "shot dead", "gore", "shake hands", "waves hello", "points at", "hands him"):
        check(bad not in text, f"beat {w}: tone guard hit {bad!r}")
check(sum(1 for b in beats if b["tier"] == "full") == 6, "six full cinematics")
slips = d["frank_slips"]["lines"]
check(len(slips) >= 8 and len(set(slips)) == len(slips) and all(len(s) <= 120 for s in slips), "frank slips: at least 8 unique short lines")
check(any(b.get("slip") for b in beats), "some beats carry a slip")
check(sum(1 for b in beats if b["channel"] == "rep") >= 2, "at least two rep visits")
# the generated table must match the JSON
before = open("docs/STORY_BEATS.md").read()
subprocess.run([sys.executable, "-I", "tools/story_table.py"], check=True, capture_output=True)
after = open("docs/STORY_BEATS.md").read()
check(before == after, "docs/STORY_BEATS.md was stale (it has now been regenerated; commit it)")
print("story validation:", "PASS" if not fails else f"{len(fails)} FAILED", f"({len(beats)} beats)")
sys.exit(len(fails))
