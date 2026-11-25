#!/usr/bin/env python3
"""P1.1: summarise a session log (a .jsonl file, or a directory: the newest file in it).
Prints minutes and percent per screen, wave lengths, time to first shot, deaths and their causes.
Usage: python3 -I tools/session_report.py <file or dir>"""
import json, os, statistics, sys


def load(path):
    if os.path.isdir(path):
        files = sorted((f for f in os.listdir(path) if f.endswith(".jsonl")), key=lambda f: os.path.getmtime(os.path.join(path, f)))
        if not files:
            sys.exit("no .jsonl files in " + path)
        path = os.path.join(path, files[-1])
    with open(path) as f:
        return path, [json.loads(l) for l in f if l.strip()]


def report(events):
    end = max((e["t"] for e in events), default=0.0)
    for e in events:
        if e["ev"] == "session_end":
            end = e["t"]
    totals, cur, since = {}, None, 0.0
    for e in events:
        if e["ev"] == "screen":
            if cur is not None:
                totals[cur] = totals.get(cur, 0.0) + e["t"] - since
            cur, since = e["enter"], e["t"]
    if cur is not None:
        totals[cur] = totals.get(cur, 0.0) + max(0.0, end - since)
    total = sum(totals.values()) or 1.0
    out = [f"session length {total / 60:.1f} min"]
    for k, v in sorted(totals.items(), key=lambda kv: -kv[1]):
        out.append(f"  {k:9s} {v / 60:6.1f} min  {100 * v / total:5.1f}%")
    away = sum(v for k, v in totals.items() if k != "fight")
    out.append(f"time not fighting (garage, menus, cutscenes): {100 * away / total:.1f}%  (target: under 30%)")
    waves = [e["seconds"] for e in events if e["ev"] == "wave_end"]
    if waves:
        out.append(f"waves: {len(waves)}, length median {statistics.median(waves):.0f} s, min {min(waves):.0f} s, max {max(waves):.0f} s  (target: 30 to 90 s)")
    else:
        out.append("waves: none finished")
    early = [e["first_contact"] for e in events if e["ev"] == "wave_end" and e.get("wave", 99) <= 5 and e.get("first_contact") is not None]
    if early:
        out.append(f"first contact in waves 1 to 5: median {statistics.median(early):.0f} s  (target: under 15 s)")
    shots = [e["t"] for e in events if e["ev"] == "first_shot"]
    out.append(f"time to first shot: {shots[0]:.0f} s  (target: under 30 s from New Game)" if shots else "time to first shot: no shot fired")
    deaths = [e for e in events if e["ev"] == "death"]
    causes = {}
    for d in deaths:
        key = f"element {d['element']} from enemy kind {d['owner_kind']}" if d.get("element") is not None else "unknown"
        causes[key] = causes.get(key, 0) + 1
    out.append(f"deaths: {len(deaths)}" + ("  (" + ", ".join(f"{k} x{n}" for k, n in causes.items()) + ")" if causes else ""))
    tiles = sum(e.get("n", 1) for e in events if e["ev"] == "tile_placed"), sum(e.get("n", 1) for e in events if e["ev"] == "tile_removed")
    out.append(f"tiles placed {tiles[0]}, removed {tiles[1]}")
    return "\n".join(out)


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    path, ev = load(sys.argv[1])
    print(f"[{path}]")
    print(report(ev))
