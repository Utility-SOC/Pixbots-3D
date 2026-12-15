#!/usr/bin/env python3
"""Cross-platform determinism check: run the three headless sim benches once and compare each state hash with perf/baseline.json.
LAN play is lockstep, so every platform must produce the baseline's hashes exactly. No timing verdict (CI machines vary).

    python3 -I tools/hash_check.py [path/to/pixbots]     # default target/release/pixbots(.exe); a .exe on Linux runs through Wine

Exit status 0 when every hash matches, 1 otherwise. Found 2026-12-15: a Windows build (mingw, run under Wine) differs from Linux on the
game bench from the first tick: an enemy's spawn heading from atan2 is one unit in the last place off. Platform maths libraries
(sin, cos, atan2, hypot, powf, exp) are not bit-identical across operating systems; + - * / and sqrt are."""
import json, os, subprocess, sys

root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
os.chdir(root)
exe = sys.argv[1] if len(sys.argv) > 1 else os.path.join("target", "release", "pixbots" + (".exe" if os.name == "nt" else ""))
benches = {
    "sim_bench_64": ["--sim-bench", "--players", "64", "--ticks", "20000"],
    "sim_bench_wave": ["--sim-bench", "--players", "64", "--ticks", "20000", "--bench-wave"],
    "sim_bench_game": ["--sim-bench", "--game-config", "--ticks", "6000"],
}
base = json.load(open(os.path.join("perf", "baseline.json")))
fails = 0
for name, args in benches.items():
    # a Windows build checked on Linux runs through Wine
    run = ["wine", exe] if exe.endswith(".exe") and os.name != "nt" else [exe]
    env = dict(os.environ, WINEDEBUG="-all")
    out = subprocess.run([*run, *args], capture_output=True, text=True, env=env).stdout
    if "ROOM_SUMMARY " not in out:
        print(f"FAIL {name}: no ROOM_SUMMARY line"); fails += 1; continue
    got = json.loads(out.split("ROOM_SUMMARY ", 1)[1].splitlines()[0])["state_hash"]
    want = base[name]["state_hash"]
    ok = got == want
    fails += not ok
    print(f"{'ok  ' if ok else 'FAIL'} {name}: {got} (baseline {want})")
print("hash check:", "PASS" if fails == 0 else f"FAIL ({fails})")
sys.exit(1 if fails else 0)
