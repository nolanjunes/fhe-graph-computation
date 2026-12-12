#!/usr/bin/env bash
# Runs a list of experiments against a fresh local server and appends the rows
# to results/encrypted_runs/results.csv (Bellman-Ford) and results_dijkstra.csv.
#
# Usage: scripts/run_sweep.sh JOBS_FILE
#   Each non-empty, non-# line of JOBS_FILE is the argument list for one client run:
#     bf <n> <edges> <seed> <k> <variant>      variant: 0 baseline, 1 rayon, 2 tree
#     dijkstra <n> <edges> <seed>
#
# Build first: cargo build --release
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
JOBS="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"
BIN="$ROOT/target/release"
OUT="$ROOT/results/encrypted_runs"
mkdir -p "$OUT"

"$BIN/server" > "$OUT/server.log" 2>&1 &
SERVER=$!
trap 'kill $SERVER 2>/dev/null || true' EXIT
sleep 2

cd "$OUT"
grep -v -e '^\s*#' -e '^\s*$' "$JOBS" | while read -r line; do
    echo "[$(date +%H:%M:%S)] client $line"
    # shellcheck disable=SC2086
    "$BIN/client" $line
done
echo "[$(date +%H:%M:%S)] all jobs done"
