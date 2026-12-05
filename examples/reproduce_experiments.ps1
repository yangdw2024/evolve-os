# One-click reproduction script (Windows PowerShell) for evolve-os v0.2.0 benchmarks.
# Usage:
#   $env:EVOLVE_API_KEY = "<your key>"
#   .\examples\reproduce_experiments.ps1              # defaults to -Sandbox auto (container if Docker/Podman exists)
#   .\examples\reproduce_experiments.ps1 -Sandbox local
param(
    [ValidateSet("container", "local", "auto")]
    [string]$Sandbox = "auto",
    [string]$Budget = "0.50"
)
$ErrorActionPreference = "Stop"

if (-not $env:EVOLVE_API_KEY) {
    Write-Error "Set `$env:EVOLVE_API_KEY before running real-LLM benchmarks."
}

$OutDir = "examples/results"
New-Item -ItemType Directory -Force $OutDir | Out-Null

Write-Host "==> Building evolve binary (release)..."
cargo build --release -p evolve-os --bin evolve
$Bin = ".\target\release\evolve.exe"

Write-Host "==> Running Bench 1: 3D PBC Molecular Neighbor-List (sandbox=$Sandbox)..."
& $Bin run --sandbox $Sandbox --llm-config llm.toml --bench-dir examples/mol-neighbor-bench `
    --db "$OutDir/mol-pbc.db" --islands 2 --iterations 6 --wall-secs 15 --max-budget-usd $Budget --run-id mol-pbc-v020
& $Bin report --db "$OutDir/mol-pbc.db" --run-id mol-pbc-v020 --max-budget-usd $Budget `
    --out "$OutDir/mol-pbc-v020.md" --json-out "$OutDir/mol-pbc-v020.json"

Write-Host "==> Running Bench 2: Euclidean TSP Heuristic (sandbox=$Sandbox)..."
& $Bin run --sandbox $Sandbox --llm-config llm.toml --bench-dir examples/tsp-bench `
    --db "$OutDir/tsp-heur.db" --islands 2 --iterations 6 --wall-secs 12 --max-budget-usd $Budget --run-id tsp-heur-v020
& $Bin report --db "$OutDir/tsp-heur.db" --run-id tsp-heur-v020 --max-budget-usd $Budget `
    --out "$OutDir/tsp-heur-v020.md" --json-out "$OutDir/tsp-heur-v020.json"

Write-Host "==> Plotting convergence & cost curves..."
python examples/plot_results.py "$OutDir/mol-pbc-v020.json" "$OutDir/tsp-heur-v020.json" `
    --left-title "Bench 1: 3D PBC Molecular Neighbor-List (Real LLM)" `
    --left-ylabel "Primary Score (Speedup vs O(N^2) - 0.002*LOC)" `
    --right-title "Bench 2: Euclidean TSP Heuristic (Real LLM)" `
    --right-ylabel "Primary Score (NN Ratio - 0.0002*LOC)" `
    --out-prefix "$OutDir/convergence_curves"
