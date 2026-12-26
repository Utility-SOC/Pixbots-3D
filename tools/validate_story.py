#!/usr/bin/env python3 -I
"""Validate config/story/beats.json and that STORY_BEATS.md is regenerated from it. Exit status = number of failures."""
import json, os, subprocess, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import workdocs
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
    check(b["tier"] in ("full", "scene"), f"beat {w}: every fifth wave is a cinematic (tier full or scene), got {b['tier']}")
    check(b["channel"] in ("cinematic", "rep"), f"beat {w}: channel cinematic, or rep for a maker's visit")
    check(b["max_seconds"] <= 40, f"beat {w}: too long ({b['max_seconds']} s)")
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
makers_seen = [b.get("maker") for b in beats if b["channel"] == "rep"]
reps = json.load(open("config/story/reps.json"))["makers"]
check(sorted(makers_seen) == sorted(reps), f"each of the eight makers' reps visits exactly once: {makers_seen} vs {sorted(reps)}")
for b in beats:
    if b["channel"] == "rep":
        check(reps.get(b.get("maker"), {}).get("visit_wave") == b["wave"], f"beat {b['wave']}: reps.json visit_wave for {b.get('maker')} disagrees")
kinds = [b.get("kind") for b in beats]
for k, n in (("parents", 3), ("bracket", 4), ("silas", 3), ("tutorial", 3), ("rep", 8), ("door", 6)):
    check(kinds.count(k) >= n, f"the brief wants at least {n} {k} scenes, found {kinds.count(k)}")
known_requires = {"paint_shop", "black_market", "bodykit_picker", "editor", "sponsorship"}
for b in beats:
    check(b.get("requires", "") in known_requires | {""}, f"beat {b['wave']}: unknown requires {b.get('requires')}")
    if b["channel"] != "rep":
        check(b.get("scene") == f"config/cutscenes/story_{b['wave']}.json" and os.path.exists(b["scene"]), f"beat {b['wave']}: scene file missing")
# the hand-written scenes: cast declared, tone guard, length, generated files up to date
sd = json.load(open("config/story/scenes.json"))
cast = sd["cast"]
BAD = ("blood", "corpse", "dies", "killed", "shot dead", "gore", "shake hands", "waves hello", "points at", "hands him", "weapon", "kill ")
def seconds(path):
    steps = json.load(open(path))["steps"]
    return sum(st.get("auto", 0) for st in steps if st["cmd"] == "say") + sum(st.get("duration", 0) for st in steps if st["cmd"] in ("wait", "enter", "exit"))
for w, sc in sd["scenes"].items():
    for st in sc["steps"]:
        if st[0] in ("in", "say", "shake", "move", "out"):
            check(st[1] in cast, f"scene {w}: unknown cast id {st[1]}")
        if st[0] == "say":
            check(len(st[2]) <= 150, f"scene {w}: a line is too long ({len(st[2])})")
            check(not any(x in st[2].lower() for x in BAD), f"scene {w}: tone guard hit in {st[2]!r}")
for mk, m in reps.items():
    for scene in ("friendly", "not_stocked", "sold_out"):
        for l in m[scene]:
            check(len(l["text"]) <= 150, f"rep {mk} {scene}: a line is too long")
            check(not any(x in l["text"].lower() for x in BAD), f"rep {mk} {scene}: tone guard hit in {l['text']!r}")
    check(len({m["mood"], m["approach"], m["squeeze"]}) == 3 and all(len(m[k]) > 40 for k in ("mood", "approach", "squeeze")), f"rep {mk}: mood, approach and squeeze are all written")
check(len({m["squeeze"] for m in reps.values()}) == 8 and len({m["mood"] for m in reps.values()}) == 8, "every rep has their own mood and their own squeeze")
for b in beats:
    paths = [b["scene"]] if b["channel"] != "rep" else [f"config/cutscenes/rep_{b['maker']}_{sc}.json" for sc in ("friendly", "not_stocked", "sold_out")]
    for pth in paths:
        if os.path.exists(pth):
            n = seconds(pth)
            check(n <= 40, f"beat {b['wave']}: {pth} runs about {n:.0f} s, over the 40 s cinematic limit")
for tool in ("tools/rep_scenes.py", "tools/story_scenes.py"):
    r = subprocess.run([sys.executable, "-I", tool, "--check"], capture_output=True, text=True)
    check(r.returncode == 0, f"{tool}: generated scenes are stale or missing (run it and commit): {r.stdout.strip()[:200]}")
# the generated table must match the JSON (only where the working documents are: a copy from GitHub has none)
table = workdocs.path("STORY_BEATS.md")
if os.path.exists(table):
    before = open(table).read()
    subprocess.run([sys.executable, "-I", "tools/story_table.py"], check=True, capture_output=True)
    check(before == open(table).read(), "STORY_BEATS.md was stale (it has now been regenerated)")
else:
    print("note: no working documents here, so the story table was not compared")
print("story validation:", "PASS" if not fails else f"{len(fails)} FAILED", f"({len(beats)} beats)")
sys.exit(len(fails))
