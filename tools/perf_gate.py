#!/usr/bin/env python3
"""Perf gate: run the headless sim bench 5x (min of N, noise is one-sided), compare to perf/baseline.json.
Fails if tick_mean_ms regresses more than `tolerance` or the state hash changes (determinism). Update the baseline
deliberately with: python3 -I tools/perf_gate.py 0 --update
--hash-only: two runs of each bench, hashes only (determinism and the baselines), no timing verdict: for a busy machine and for pushes."""
import json, subprocess, sys, os
root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
os.chdir(root)
prior_fail = int(sys.argv[1]) if len(sys.argv) > 1 else 0
update = "--update" in sys.argv
hash_only = "--hash-only" in sys.argv
N = 2 if hash_only else 5
def run(extra=()):
    out = subprocess.run(["target/release/pixbots", "--sim-bench", "--players", "64", "--ticks", "20000", *extra], capture_output=True, text=True).stdout
    return json.loads(out.split("ROOM_SUMMARY ", 1)[1])
runs = [run() for _ in range(N)]
best = min(runs, key=lambda r: r["tick_mean_ms"])
hashes = {r["state_hash"] for r in runs}
cur = {"tick_mean_ms": best["tick_mean_ms"], "state_hash": best["state_hash"]}
# the wave scenario: one player through the director with capture rings on (the plain bench never starts a wave)
wruns = [run(["--bench-wave"]) for _ in range(N)]
wbest = min(wruns, key=lambda r: r["tick_mean_ms"])
whashes = {r["state_hash"] for r in wruns}
wcur = {"tick_mean_ms": wbest["tick_mean_ms"], "state_hash": wbest["state_hash"]}
# the game's own configuration (P1.2): every system the game runs with, the real roster, wave 10
def run_game():
    out = subprocess.run(["target/release/pixbots", "--sim-bench", "--game-config", "--ticks", "6000"], capture_output=True, text=True).stdout
    return json.loads(out.split("ROOM_SUMMARY ", 1)[1])
gruns = [run_game() for _ in range(N)]
gbest = min(gruns, key=lambda r: r["tick_mean_ms"])
ghashes = {r["state_hash"] for r in gruns}
gcur = {"tick_mean_ms": gbest["tick_mean_ms"], "state_hash": gbest["state_hash"]}
path = "perf/baseline.json"
if (update and not hash_only) or not os.path.exists(path):
    json.dump({"tolerance": 0.25, "sim_bench_64": cur, "sim_bench_wave": wcur, "sim_bench_game": gcur}, open(path, "w"), indent=2); print("baseline written", cur, wcur, gcur); sys.exit(prior_fail)
base = json.load(open(path))
b = base["sim_bench_64"]; tol = base.get("tolerance", 0.25)
fail = prior_fail
if len(hashes) != 1: print("FAIL: sim hash differs between runs (non-deterministic)", hashes); fail += 1
if cur["state_hash"] != b["state_hash"]: print("FAIL: sim hash changed vs baseline (intended? re-baseline with --update)", cur["state_hash"], b["state_hash"]); fail += 1
if not hash_only and cur["tick_mean_ms"] > b["tick_mean_ms"] * (1 + tol): print("FAIL: tick_mean_ms %.5f > baseline %.5f +%d%%" % (cur["tick_mean_ms"], b["tick_mean_ms"], tol * 100)); fail += 1
wb = base.get("sim_bench_wave")
if wb:
    if len(whashes) != 1: print("FAIL: wave bench hash differs between runs (non-deterministic)", whashes); fail += 1
    if wcur["state_hash"] != wb["state_hash"]: print("FAIL: wave bench hash changed vs baseline", wcur["state_hash"], wb["state_hash"]); fail += 1
    if not hash_only and wcur["tick_mean_ms"] > wb["tick_mean_ms"] * (1 + tol): print("FAIL: wave bench tick_mean_ms %.5f > baseline %.5f" % (wcur["tick_mean_ms"], wb["tick_mean_ms"])); fail += 1
    print("wave bench:", wcur, "baseline", wb)
gb = base.get("sim_bench_game")
if gb:
    if len(ghashes) != 1: print("FAIL: game bench hash differs between runs (non-deterministic)", ghashes); fail += 1
    if gcur["state_hash"] != gb["state_hash"]: print("FAIL: game bench hash changed vs baseline", gcur["state_hash"], gb["state_hash"]); fail += 1
    if not hash_only and gcur["tick_mean_ms"] > gb["tick_mean_ms"] * (1 + tol): print("FAIL: game bench tick_mean_ms %.5f > baseline %.5f" % (gcur["tick_mean_ms"], gb["tick_mean_ms"])); fail += 1
    print("game bench:", gcur, "baseline", gb)
print("perf gate%s:" % (" (hashes only)" if hash_only else ""), "PASS" if fail == prior_fail else "FAIL", cur, "baseline", b)
sys.exit(fail)
