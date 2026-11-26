#!/usr/bin/env bash
# Publish the work branch to origin/main: refuse unless the tree is clean and the tests pass, fast-forward main to the branch, push, and
# switch back. Usage: tools/push_main.sh [branch]   (default: the current branch)
set -euo pipefail
cd "$(dirname "$0")/.."
branch="${1:-$(git rev-parse --abbrev-ref HEAD)}"
[ "$branch" != "main" ] || { echo "run this from the work branch (or pass its name)"; exit 2; }
[ -z "$(git status --porcelain)" ] || { echo "working tree is not clean; commit first"; exit 2; }
echo "== tests"; cargo test --workspace --release 2>&1 | grep -E "test result|FAILED|panicked|^error" || true
cargo test --workspace --release >/dev/null 2>&1 || { echo "tests failed: not pushing"; exit 1; }
echo "== rules"; python3 -I tools/check_rules.py --base origin/main || { echo "a rule failed (tools/check_rules.py): not pushing"; exit 1; }
git checkout -q main
git merge --ff-only "$branch"
git push origin main
git checkout -q "$branch"
echo "pushed $(git rev-parse --short main) to origin/main"
