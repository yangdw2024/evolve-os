# evolve-os

[![DOI](https://zenodo.org/badge/DOI/10.5281/zenodo.24932709.svg)](https://doi.org/10.5281/zenodo.24932709)
[![Release](https://img.shields.io/github/v/release/yangdw2024/evolve-os?style=flat-square&color=2563eb&label=Release)](https://github.com/yangdw2024/evolve-os/releases) [![CI](https://img.shields.io/github/actions/workflow/status/yangdw2024/evolve-os/ci.yml?branch=main&style=flat-square&logo=githubactions&logoColor=white&label=CI)](https://github.com/yangdw2024/evolve-os/actions/workflows/ci.yml) [![Website](https://img.shields.io/badge/Website-Live_Portal-2563eb?style=flat-square&logo=githubpages&logoColor=white)](https://yangdw2024.github.io/evolve-os/) [![License](https://img.shields.io/github/license/yangdw2024/evolve-os?style=flat-square)](LICENSE) [![Platform](https://img.shields.io/badge/platform-Windows_%7C_macOS_%7C_Linux-475569?style=flat-square)](https://yangdw2024.github.io/evolve-os/)

A local, contract-first **self-evolving algorithm & code research platform** in Rust (AlphaEvolve-style):
multiple islands of candidates evolve through LLM-proposed `SEARCH/REPLACE` patches,
are evaluated inside kernel-isolated **Docker/Podman containers** (or a local process sandbox for trusted dev),
archived in a SQLite WAL **MAP-Elites** grid, and promoted only after passing a hidden **Holdout** gate.

```
sample Parent + Inspirations ─▶ LLM (Fast / Strong, budget-guarded) ─▶ SEARCH/REPLACE patch
        ▲                                                                    │
        │                                                                    ▼
 MAP-Elites grid ◀── train Mark ◀── verifier (/artifact:ro) ◀── ContainerSandboxNode (--network=none, --read-only)
        │
        └─ new global best ─▶ holdout verifier (zero feedback) ─▶ accept champion | rollback + blacklist
```

![evolve-os Reproducible Convergence & Cost Curves](examples/results/convergence_curves.svg)

## Why evolve-os?

1. **Safe to run untrusted LLM mutations** — `ContainerSandboxNode` executes untrusted candidate builds and verifiers inside ephemeral Docker/Podman containers with `--network=none`, `--read-only`, non-root `--user 65534:65534`, `--cap-drop=ALL`, `--security-opt=no-new-privileges:true`, `--memory`, `--cpus`, `--pids-limit`, and hard timeout container kill (`rm -f`).
2. **Hard integer micro-USD budget guard** — every model call executes an atomic `reserve → complete → settle` (or `release` on transient failure) transaction in SQLite WAL; concurrent islands cannot overspend.
3. **Holdout zero-leak guarantee** — Holdout marks never carry feedback (`CHECK (is_holdout = 0 OR public_feedback IS NULL)`), never enter `map_elites_grid`, and never reach prompts. Overfitted champions are automatically rolled back and marked `blacklisted`.
4. **Reproducible observability** — `evolve audit` verifies cross-table invariants; `evolve report --run-id ...` exports a full Markdown report, per-model micro-USD cost breakdown, Holdout table, and Seed-vs-Champion unified diff.

## Sandbox Security & Threat Model

**Always use `--sandbox container` (Docker or Podman) when evolving untrusted LLM-generated code.**

| Isolation Dimension | `ContainerSandboxNode` (**Recommended Default for Untrusted Code**) | `LocalSandboxNode` (Trusted Dev / CI Only) |
|---|---|---|
| Network access | **Kernel-enforced** (`--network=none` network namespace) | Advisory only (proxy env vars to dead port; raw sockets NOT blocked) |
| Filesystem write boundary | **Kernel-enforced** (`--read-only` rootfs, `/artifact:ro`, `/verifier:ro`, bounded `/tmp` tmpfs) | Host temp dir + read-only file permissions (does NOT stop writes to other host paths) |
| Privilege / capabilities | Non-root `--user 65534:65534`, `--cap-drop=ALL`, `no-new-privileges` | Inherits current host OS user |
| Memory / CPU / fork bombs | **Cgroup-enforced** (`--memory`, `--memory-swap`, `--cpus`, `--pids-limit`) | Wall-clock timeout + process-tree kill only (no cgroup RAM/PID cap) |
| Wall-clock timeout | Hard kill + explicit `<runtime> rm -f <container>` | Hard process-tree kill (`taskkill /T /F` / `kill -KILL -pgid`) |
| Holdout zero-leak | Stderr uncaptured (`Stdio::null()`), `public_feedback = None` | Stderr uncaptured (`Stdio::null()`), `public_feedback = None` |

## Reproducible Benchmark Results

All runs below were executed with `evolve-os`, audited with `0` ledger/holdout violations, and exported via `evolve report` into [`examples/results/`](examples/results/).

| Experiment | Mode & Models | Verifier Seeds | Seed → Best Train | Seed → Best Holdout | Calls / Repairs | Settled Cost | Report |
|---|---|---|---|---|---|---|---|
| **Euclidean TSP Heuristic** (`tsp-1`, 2 islands × 5 iter) | Real LLM: `gemini-3.8-flash-low` (Fast) + `claude-sonnet-5-5-medium` (Strong) | Train `0..11`, Holdout `1000..1011` | `0.3127 → 1.2014` (+0.889) | `0.2794 → 1.2155` (pass) | 11 settled / 1/1 repaired | `$0.050854` (50,854 µUSD) | [`tsp-1.md`](examples/results/tsp-1.md) |
| **Toy Classifier** (`real-1`, 2 islands × 5 iter) | Real LLM: `gemini-3.8-flash-low` + `claude-sonnet-5-5-medium` | Train `1..200`, Holdout `1000..1400` | `0.7980 → 0.9990` (+0.201) | `0.7980 → 0.9990` (pass) | 10 settled / 0 needed | `$0.037807` (37,807 µUSD) | [`real-1.md`](examples/results/real-1.md) |
| **Adversarial Holdout Gate** (`demo-1`, 2 islands × 10 iter) | Deterministic adversarial `--mock-llm` | Train `1..200`, Holdout `1000..1400` | `0.7980 → 0.9980` | **1 overfit blacklisted**, 1 hang refused, 3 503s released | 24 settled / 4/4 repaired | `$0.016710` (mock list price) | [`demo-1-adversarial-mock.md`](examples/results/demo-1-adversarial-mock.md) |
| **3D PBC Molecular Neighbor-List** (`examples/mol-neighbor-bench`) | Ready for live LLM (`O(N^2)` → 3D cell-list, exactness-gated + small-box aliasing Holdout) | Train `101..104`, Holdout `2001..2004` | Seed verified: `1.01x` (`0.966`) | Seed verified: `1.00x` (`0.954`) | Run via reproduce script below | Capped at `$0.50` | [`TASK.md`](examples/mol-neighbor-bench/TASK.md) |

> **Honest note on `mol-neighbor-bench`**: the benchmark verifier and seed are verified and tested, and wired into the one-click reproduction scripts below; a live LLM run was not included in the v0.2.0 table because the local OpenAI-compatible proxy was offline during the release build.

### One-Click Reproduction

```bash
export EVOLVE_API_KEY=...
bash examples/reproduce_experiments.sh container   # recommended (Docker/Podman)
# PowerShell (Windows):
#   $env:EVOLVE_API_KEY = "..."
#   .\examples\reproduce_experiments.ps1 -Sandbox auto
```

## Install

| Channel | Command |
|---|---|
| Prebuilt binaries | [GitHub Releases](https://github.com/yangdw2024/evolve-os/releases) |
| Cargo | `cargo install evolve-os` |
| PyPI (ships the `evolve` binary) | `pip install evolve-os` |
| npm (downloads the release binary) | `npx evolve-os --help` |

Benches run their verifiers with Python 3 (standard library only); set `EVOLVE_PYTHON` if `python` is not on `PATH`.

## Quick start

```bash
git clone https://github.com/yangdw2024/evolve-os && cd evolve-os

# 1. Offline end-to-end smoke test (deterministic mock LLM, still exercises the budget ledger)
cargo run -p evolve-os --bin evolve -- run --mock-llm --islands 2 --iterations 10 --db smoke.db --run-id smoke-1

# 2. Real OpenAI-compatible model inside Docker/Podman container sandbox (default $0.50 hard cap)
export EVOLVE_API_KEY=...            # PowerShell: $env:EVOLVE_API_KEY = "..."
cargo run -p evolve-os --bin evolve -- run --sandbox container --llm-config llm.toml \
    --bench-dir examples/mol-neighbor-bench --islands 2 --iterations 6 --wall-secs 15 --db mol.db --run-id mol-1

# 3. Audit invariants and export Markdown report + Seed-vs-Champion code diff
cargo run -p evolve-os --bin evolve -- audit --db mol.db --run-id mol-1 --max-budget-usd 0.50
cargo run -p evolve-os --bin evolve -- report --db mol.db --run-id mol-1 --max-budget-usd 0.50 --out mol-report.md
```

The default hard budget is **$0.50** per run; going above it requires `--allow-budget-above-cap`.

## Workspace

| Crate (crates.io name) | Purpose |
|---|---|
| `evolveos-core-contracts` | frozen errors, types and traits (`ExecutionNode`, `EvolutionArchive`, `BudgetLedger`, `LlmClient`) |
| `evolveos-ledger-sqlite` | SQLite WAL ledger, blobs, lineage, budget reservations, MAP-Elites islands, audit & report queries |
| `evolveos-llm-router` | `BudgetedLlmRouter` + OpenAI-compatible client, model catalog, prompt dedup |
| `evolveos-node-runtime` | `ContainerSandboxNode` (Docker/Podman), `LocalSandboxNode`, SEARCH/REPLACE patch protocol |
| `evolve-os` | multi-island engine, mock mutator, `evolve` CLI (`run` / `audit` / `report`) |

## License

MIT

---

## Governance & Resources

- **Interactive Website**: [https://yangdw2024.github.io/evolve-os/](https://yangdw2024.github.io/evolve-os/)
- **Trust & Policies**: [Security Policy](SECURITY.md) · [Contributing](CONTRIBUTING.md) · [Code of Conduct](CODE_OF_CONDUCT.md) · [Changelog](CHANGELOG.md)
