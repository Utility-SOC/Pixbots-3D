#!/usr/bin/env python3
"""Perf gate: run the headless sim bench 5x (min of N, noise is one-sided), compare to perf/baseline.json.
Fails if tick_mean_ms regresses more than `tolerance` or the state hash changes (determinism). Update the baseline
deliberately with: python3 -I tools/perf_gate.py 0 --update"""
import json, subprocess, sys, os
root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
os.chdir(root)
prior_fail = int(sys.argv[1]) if len(sys.argv) > 1 else 0
update = "--update" in sys.argv
def run():
    out = subprocess.run(["target/release/pixbots", "--sim-bench", "--players", "64", "--ticks", "20000"], capture_output=True, text=True).stdout
    return json.loads(out.split("ROOM_SUMMARY ", 1)[1])
runs = [run() for _ in range(5)]
best = min(runs, key=lambda r: r["tick_mean_ms"])
hashes = {r["state_hash"] for r in runs}
cur = {"tick_mean_ms": best["tick_mean_ms"], "state_hash": best["state_hash"]}
path = "perf/baseline.json"
if update or not os.path.exists(path):
    json.dump({"tolerance": 0.25, "sim_bench_64": cur}, open(path, "w"), indent=2); print("baseline written", cur); sys.exit(prior_fail)
base = json.load(open(path))
b = base["sim_bench_64"]; tol = base.get("tolerance", 0.25)
fail = prior_fail
if len(hashes) != 1: print("FAIL: sim hash differs between runs (non-deterministic)", hashes); fail += 1
if cur["state_hash"] != b["state_hash"]: print("FAIL: sim hash changed vs baseline (intended? re-baseline with --update)", cur["state_hash"], b["state_hash"]); fail += 1
if cur["tick_mean_ms"] > b["tick_mean_ms"] * (1 + tol): print("FAIL: tick_mean_ms %.5f > baseline %.5f +%d%%" % (cur["tick_mean_ms"], b["tick_mean_ms"], tol * 100)); fail += 1
print("perf gate:", "PASS" if fail == prior_fail else "FAIL", cur, "baseline", b)
sys.exit(fail)
