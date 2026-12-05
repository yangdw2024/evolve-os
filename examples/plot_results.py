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
plt.rcParams["svg.fonttype"] = "none"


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


def write_clean_svg(path: Path, left: dict, right: dict, lt: str, ly: str, rt: str, ry: str) -> None:
    """Writes a compact, crisp, GitHub-safe vector SVG (~12 KB, zero font-outline bloat)."""
    from xml.sax.saxutils import escape

    W, H = 1040, 620
    parts = [
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {H}" width="{W}" height="{H}" '
        'font-family="system-ui,-apple-system,Segoe UI,Helvetica,Arial,sans-serif">',
        f'<rect width="{W}" height="{H}" fill="#ffffff"/>',
        f'<text x="{W//2}" y="26" text-anchor="middle" font-size="16" font-weight="700" fill="#1f2328">'
        'evolve-os v0.2.0 — Reproducible Real-LLM Multi-Island MAP-Elites + Holdout Benchmarks</text>',
    ]

    def panel(ox: int, oy: int, pw: int, ph: int, title: str, subtitle: str, xlabel: str, ylabel: str,
              ymin: float, ymax: float, n_x: int):
        parts.append(f'<rect x="{ox}" y="{oy}" width="{pw}" height="{ph}" fill="#fafbfc" stroke="#d0d7de" rx="4"/>')
        parts.append(f'<text x="{ox+pw//2}" y="{oy-20}" text-anchor="middle" font-size="12" font-weight="700" fill="#1f2328">{escape(title)}</text>')
        parts.append(f'<text x="{ox+pw//2}" y="{oy-6}" text-anchor="middle" font-size="10.5" fill="#57606a">{escape(subtitle)}</text>')
        parts.append(f'<text x="{ox+pw//2}" y="{oy+ph+30}" text-anchor="middle" font-size="10.5" fill="#57606a">{escape(xlabel)}</text>')
        parts.append(f'<text x="{ox-42}" y="{oy+ph//2}" text-anchor="middle" font-size="10.5" fill="#57606a" transform="rotate(-90 {ox-42} {oy+ph//2})">{escape(ylabel)}</text>')
        for k in range(5):
            yv = ymin + (ymax - ymin) * k / 4.0
            py = oy + ph - (k / 4.0) * ph
            parts.append(f'<line x1="{ox}" y1="{py:.1f}" x2="{ox+pw}" y2="{py:.1f}" stroke="#e6ebf1" stroke-dasharray="3,3"/>')
            parts.append(f'<text x="{ox-6}" y="{py+3.5:.1f}" text-anchor="end" font-size="9.5" fill="#57606a">{yv:.3f}</text>')
        step = max(1, n_x // 6)
        for i in range(1, n_x + 1, step):
            px = ox + ((i - 1) / max(n_x - 1, 1)) * pw
            parts.append(f'<text x="{px:.1f}" y="{oy+ph+14}" text-anchor="middle" font-size="9.5" fill="#57606a">{i}</text>')

    def draw_exp(col: int, data: dict, title: str, ylabel: str):
        ox = 72 if col == 0 else 585
        pw, ph = 425, 200
        curve = data["audit"]["score_curve"]
        holdouts = data.get("holdout_curve", [])
        costs = data.get("cost_curve", [])
        n = max(len(curve), 1)
        vals = [p["primary_score"] for p in curve] + [h["primary_score"] for h in holdouts]
        ymin = min(vals) * 0.9 if vals else 0.0
        ymax = max(vals) * 1.06 if vals else 1.0
        if ymax <= ymin:
            ymax = ymin + 1.0
        seed_s = data["seed"]["train_score"] if data.get("seed") else vals[0]
        best_s = data["best"]["train_score"] if data.get("best") else max(vals)
        best_h = data["best"].get("holdout_score") if data.get("best") else None
        sub = f"Seed {seed_s:.3f} -> Best Train {best_s:.3f}" + (f" | Holdout {best_h:.3f}" if best_h is not None else "")
        panel(ox, 74, pw, ph, title, sub, "Evaluated Candidate # (2 Islands)", ylabel, ymin, ymax, n)
        sx = lambda idx: ox + ((idx - 1) / max(n - 1, 1)) * pw
        sy = lambda v: 74 + ph - ((v - ymin) / (ymax - ymin)) * ph
        # Step line for best_so_far
        pts = []
        for i, p in enumerate(curve, 1):
            x, y = sx(i), sy(p["best_so_far"])
            if pts:
                pts.append(f"{x:.1f},{pts[-1].split(',')[1]}")
            pts.append(f"{x:.1f},{y:.1f}")
        parts.append(f'<polyline fill="none" stroke="#1f6feb" stroke-width="2.2" points="{" ".join(pts)}"/>')
        cid_to_x = {p["candidate_id"]: i for i, p in enumerate(curve, 1)}
        for i, p in enumerate(curve, 1):
            c = "#2ea043" if p["passed"] else "#cf222e"
            parts.append(f'<circle cx="{sx(i):.1f}" cy="{sy(p["primary_score"]):.1f}" r="3.6" fill="{c}"/>')
        for h in holdouts:
            if h["candidate_id"] in cid_to_x:
                i = cid_to_x[h["candidate_id"]]
                parts.append(f'<circle cx="{sx(i):.1f}" cy="{sy(h["primary_score"]):.1f}" r="6.2" fill="none" stroke="#8250df" stroke-width="1.8"/>')
        # Legend (top)
        parts.append(f'<rect x="{ox+pw-158}" y="{74+ph-56}" width="152" height="50" fill="#ffffff" fill-opacity="0.92" stroke="#d0d7de" rx="3"/>')
        parts.append(f'<line x1="{ox+pw-150}" y1="{74+ph-42}" x2="{ox+pw-134}" y2="{74+ph-42}" stroke="#1f6feb" stroke-width="2.2"/><text x="{ox+pw-128}" y="{74+ph-39}" font-size="9" fill="#1f2328">Best active (Train)</text>')
        parts.append(f'<circle cx="{ox+pw-142}" cy="{74+ph-28}" r="3.3" fill="#2ea043"/><text x="{ox+pw-128}" y="{74+ph-25}" font-size="9" fill="#1f2328">Train pass</text>')
        parts.append(f'<circle cx="{ox+pw-142}" cy="{74+ph-14}" r="4.8" fill="none" stroke="#8250df" stroke-width="1.6"/><text x="{ox+pw-128}" y="{74+ph-11}" font-size="9" fill="#1f2328">Holdout verified</text>')

        # Cost subplot
        cy0 = 365
        total_usd = data["audit"]["llm_spent_micro_usd"] / 1_000_000.0
        nc = max(len(costs), 1)
        cmax = max([c["cumulative_micro_usd"] / 1_000_000.0 for c in costs] + [0.001]) * 1.12
        panel(ox, cy0, pw, ph, f"Real LLM Cost Curve (Total ${total_usd:.4f} / $0.50 cap)",
              f"{len(costs)} settled calls (blue=Fast, magenta=Strong)", "Settled LLM Call #", "Cumulative Cost (USD)", 0.0, cmax, nc)
        cx_fn = lambda idx: ox + ((idx - 1) / max(nc - 1, 1)) * pw
        cy_fn = lambda v: cy0 + ph - (v / cmax) * ph
        cpts = [f"{cx_fn(c['call_index']):.1f},{cy_fn(c['cumulative_micro_usd']/1e6):.1f}" for c in costs]
        if cpts:
            parts.append(f'<polyline fill="none" stroke="#24292f" stroke-width="1.8" points="{" ".join(cpts)}"/>')
        for c in costs:
            x, y = cx_fn(c["call_index"]), cy_fn(c["cumulative_micro_usd"] / 1e6)
            col_pt = "#bf3989" if c["tier"] == "strong" else "#0969da"
            parts.append(f'<circle cx="{x:.1f}" cy="{y:.1f}" r="3.8" fill="{col_pt}"/>')

    draw_exp(0, left, lt, ly)
    draw_exp(1, right, rt, ry)
    parts.append("</svg>\n")
    path.write_text("\n".join(parts), encoding="utf-8")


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
    write_clean_svg(
        Path(f"{prefix}.svg"),
        left,
        right,
        args.left_title,
        args.left_ylabel,
        args.right_title,
        args.right_ylabel,
    )
    print(f"wrote {prefix}.png and {prefix}.svg")


if __name__ == "__main__":
    main()
