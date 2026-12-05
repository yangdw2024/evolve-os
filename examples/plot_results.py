#!/usr/bin/env python3
"""Plot reproducible convergence & micro-USD cost curves from `evolve report --json-out` exports.

Usage:
    python examples/plot_results.py \
        examples/results/mol-pbc-v020.json \
        examples/results/tsp-heur-v020.json \
        --out-prefix examples/results/convergence_curves
"""
import argparse
import json
from pathlib import Path

import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt


def load(path: str) -> dict:
    with open(path, encoding="utf-8") as fh:
        return json.load(fh)


def plot_experiment(ax_score, ax_cost, data: dict, title: str, ylabel: str) -> None:
    curve = data["audit"]["score_curve"]
    holdouts = data.get("holdout_curve", [])
    costs = data.get("cost_curve", [])

    xs = list(range(1, len(curve) + 1))
    best = [pt["best_so_far"] for pt in curve]
    raw = [pt["primary_score"] for pt in curve]
    cid_to_x = {pt["candidate_id"]: i + 1 for i, pt in enumerate(curve)}

    # Plot individual train evaluations
    passed_x = [x for x, pt in zip(xs, curve) if pt["passed"] and pt["status"] == "active"]
    passed_y = [y for y, pt in zip(raw, curve) if pt["passed"] and pt["status"] == "active"]
    fail_x = [x for x, pt in zip(xs, curve) if not pt["passed"]]
    fail_y = [y for y, pt in zip(raw, curve) if not pt["passed"]]
    blk_x = [x for x, pt in zip(xs, curve) if pt["status"] == "blacklisted"]
    blk_y = [y for y, pt in zip(raw, curve) if pt["status"] == "blacklisted"]

    ax_score.step(xs, best, where="post", color="#1f6feb", linewidth=2.2, label="Best active (Train)")
    ax_score.scatter(passed_x, passed_y, color="#2ea043", s=34, alpha=0.85, zorder=4, label="Train pass")
    if fail_x:
        ax_score.scatter(fail_x, fail_y, color="#cf222e", marker="x", s=40, zorder=4, label="Train fail")
    if blk_x:
        ax_score.scatter(blk_x, blk_y, color="#d29922", marker="D", s=46, zorder=5, label="Holdout blacklisted")

    # Overlay holdout verification points aligned to their candidate eval index
    hx = [cid_to_x[h["candidate_id"]] for h in holdouts if h["candidate_id"] in cid_to_x]
    hy = [h["primary_score"] for h in holdouts if h["candidate_id"] in cid_to_x]
    if hx:
        ax_score.scatter(
            hx, hy, facecolors="none", edgecolors="#8250df", linewidths=1.8, s=78, zorder=6,
            label="Holdout verified"
        )

    seed_s = data["seed"]["train_score"] if data.get("seed") else raw[0]
    best_s = data["best"]["train_score"] if data.get("best") else max(best)
    best_h = data["best"].get("holdout_score") if data.get("best") else None
    subtitle = f"Seed {seed_s:.3f} -> Best Train {best_s:.3f}"
    if best_h is not None:
        subtitle += f" | Holdout {best_h:.3f}"
    ax_score.set_title(f"{title}\n{subtitle}", fontsize=10.5, fontweight="bold")
    ax_score.set_xlabel("Evaluated Candidate # (2 Islands)")
    ax_score.set_ylabel(ylabel)
    ax_score.grid(True, linestyle="--", alpha=0.35)
    ax_score.legend(loc="lower right", fontsize=8, framealpha=0.9)

    # Bottom subplot: cumulative real cost (USD) per LLM call, colored by Fast vs Strong tier
    cx = [c["call_index"] for c in costs]
    cy = [c["cumulative_micro_usd"] / 1_000_000.0 for c in costs]
    ax_cost.plot(cx, cy, color="#24292f", linewidth=1.8, label="Cumulative spend ($)")
    fast_x = [c["call_index"] for c in costs if c["tier"] == "fast"]
    fast_y = [c["cumulative_micro_usd"] / 1_000_000.0 for c in costs if c["tier"] == "fast"]
    strong_x = [c["call_index"] for c in costs if c["tier"] == "strong"]
    strong_y = [c["cumulative_micro_usd"] / 1_000_000.0 for c in costs if c["tier"] == "strong"]
    if fast_x:
        ax_cost.scatter(fast_x, fast_y, color="#0969da", s=34, zorder=4, label="Fast tier call")
    if strong_x:
        ax_cost.scatter(strong_x, strong_y, color="#bf3989", marker="^", s=46, zorder=5, label="Strong tier call")

    total_usd = data["audit"]["llm_spent_micro_usd"] / 1_000_000.0
    ax_cost.set_title(
        f"Real LLM Cost Curve (Total ${total_usd:.4f} / $0.50 cap, {len(costs)} settled calls)",
        fontsize=9.5,
    )
    ax_cost.set_xlabel("Settled LLM Call #")
    ax_cost.set_ylabel("Cumulative Cost (USD)")
    ax_cost.grid(True, linestyle="--", alpha=0.35)
    ax_cost.legend(loc="upper left", fontsize=8, framealpha=0.9)


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("left_json", help="JSON report for left column experiment")
    parser.add_argument("right_json", help="JSON report for right column experiment")
    parser.add_argument("--left-title", default="Bench 1: Euclidean TSP Heuristic (Real LLM)")
    parser.add_argument("--left-ylabel", default="Primary Score (NN Ratio - 0.0002*LOC)")
    parser.add_argument("--right-title", default="Bench 2: Toy Classifier (Real LLM)")
    parser.add_argument("--right-ylabel", default="Primary Score (Accuracy - 0.001*LOC)")
    parser.add_argument("--out-prefix", default="examples/results/convergence_curves")
    args = parser.parse_args()

    left = load(args.left_json)
    right = load(args.right_json)

    fig, axes = plt.subplots(2, 2, figsize=(12.5, 7.6), dpi=160)
    plot_experiment(axes[0, 0], axes[1, 0], left, args.left_title, args.left_ylabel)
    plot_experiment(axes[0, 1], axes[1, 1], right, args.right_title, args.right_ylabel)

    fig.suptitle(
        "evolve-os v0.2.0 — Reproducible Real-LLM Multi-Island MAP-Elites + Holdout Benchmarks",
        fontsize=12.5,
        fontweight="bold",
        y=0.99,
    )
    fig.tight_layout(rect=[0, 0, 1, 0.96])

    prefix = Path(args.out_prefix)
    prefix.parent.mkdir(parents=True, exist_ok=True)
    fig.savefig(f"{prefix}.png", dpi=180)
    fig.savefig(f"{prefix}.svg")
    print(f"wrote {prefix}.png and {prefix}.svg")


if __name__ == "__main__":
    main()
