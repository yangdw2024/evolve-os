#!/usr/bin/env bash
# One-click reproduction script for the two evolve-os v0.2.0 benchmark experiments.
# Requires:
#   - EVOLVE_API_KEY set in environment (OpenAI-compatible endpoint configured in llm.toml)
#   - Python 3.10+ (with matplotlib only if re-plotting figures)
#   - Docker/Podman recommended (`--sandbox container`, default); pass `local` as $1 for process sandbox.
set -euo pipefail

SANDBOX="${1:-container}"
BUDGET="${EVOLVE_BUDGET:-0.50}"
OUT_DIR="examples/results"
mkdir -p "$OUT_DIR"

if [[ -z "${EVOLVE_API_KEY:-}" ]]; then
  echo "error: set EVOLVE_API_KEY before running real-LLM benchmarks" >&2
  exit 1
fi

echo "==> Building evolve binary (release)..."
cargo build --release -p evolve-os --bin evolve
BIN="./target/release/evolve"

echo "==> Running Bench 1: 3D PBC Molecular Neighbor-List (sandbox=$SANDBOX)..."
"$BIN" run \
  --sandbox "$SANDBOX" \
  --llm-config llm.toml \
  --bench-dir examples/mol-neighbor-bench \
  --db "$OUT_DIR/mol-pbc.db" \
  --islands 2 --iterations 6 --wall-secs 15 \
  --max-budget-usd "$BUDGET" \
  --run-id mol-pbc-v020

"$BIN" report \
  --db "$OUT_DIR/mol-pbc.db" \
  --run-id mol-pbc-v020 \
  --max-budget-usd "$BUDGET" \
  --out "$OUT_DIR/mol-pbc-v020.md" \
  --json-out "$OUT_DIR/mol-pbc-v020.json"

echo "==> Running Bench 2: Euclidean TSP Heuristic (sandbox=$SANDBOX)..."
"$BIN" run \
  --sandbox "$SANDBOX" \
  --llm-config llm.toml \
  --bench-dir examples/tsp-bench \
  --db "$OUT_DIR/tsp-heur.db" \
  --islands 2 --iterations 6 --wall-secs 12 \
  --max-budget-usd "$BUDGET" \
  --run-id tsp-heur-v020

"$BIN" report \
  --db "$OUT_DIR/tsp-heur.db" \
  --run-id tsp-heur-v020 \
  --max-budget-usd "$BUDGET" \
  --out "$OUT_DIR/tsp-heur-v020.md" \
  --json-out "$OUT_DIR/tsp-heur-v020.json"

echo "==> Plotting convergence & cost curves..."
python3 examples/plot_results.py \
  "$OUT_DIR/mol-pbc-v020.json" \
  "$OUT_DIR/tsp-heur-v020.json" \
  --left-title "Bench 1: 3D PBC Molecular Neighbor-List (Real LLM)" \
  --left-ylabel "Primary Score (Speedup vs O(N^2) - 0.002*LOC)" \
  --right-title "Bench 2: Euclidean TSP Heuristic (Real LLM)" \
  --right-ylabel "Primary Score (NN Ratio - 0.0002*LOC)" \
  --out-prefix "$OUT_DIR/convergence_curves"
