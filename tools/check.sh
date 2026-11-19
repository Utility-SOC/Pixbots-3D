#!/usr/bin/env bash
# Run every check: unit tests (all crates) + determinism of the headless sim bench + perf gate against perf/baseline.json.
# Exit status = number of failed steps. Usage: tools/check.sh [--no-perf]
cd "$(dirname "$0")/.." || exit 1
fail=0
echo "== cargo test --workspace"; cargo test --workspace --release 2>&1 | grep -E 'test result|FAILED|panicked' ; [ "${PIPESTATUS[0]}" = 0 ] || fail=$((fail+1))
[ "$1" = "--no-perf" ] && exit $fail
cargo build --release 2>&1 | grep -E '^error' && fail=$((fail+1))
exec python3 -I tools/perf_gate.py "$fail"
