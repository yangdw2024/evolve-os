"""Deterministic 3D PBC Molecular Neighbor-List Benchmark (pure Python stdlib).

The candidate `solution.py` exposes:
    find_pairs(coords, box_len, cutoff) -> list[tuple[int, int]]

where `coords` is a list of (x, y, z) floats in [0, box_len), `box_len > 0` is a cubic
periodic simulation box length, and `cutoff > 0` (always < box_len / 2).
Must return all unique unordered pairs (i, j) with 0 <= i < j < len(coords) whose
minimum-image Euclidean distance is strictly less than `cutoff`.

Scoring:
  - Exactness gate: output pair set MUST match the reference O(N^2) minimum-image
    ground truth on every instance (zero missing, zero false positives, zero duplicates).
  - Hardware-normalized speedup: `ref_ms / cand_ms` (measured in the same process).
  - `primary_score = speedup - 0.002 * loc` (1.0 ~= O(N^2) baseline; higher is faster).
"""
import json
import math
import os
import random
import subprocess
import sys
import time

RUNNER = r"""
import json, sys, time
sys.dont_write_bytecode = True
sys.path.insert(0, ".")
from solution import find_pairs

payload = json.loads(sys.stdin.read())
instances = payload["instances"]
# Warmup on first instance to stabilize bytecode/imports, then time all instances.
_ = find_pairs(instances[0]["coords"], instances[0]["box_len"], instances[0]["cutoff"])
t0 = time.perf_counter()
results = []
for inst in instances:
    pairs = find_pairs(inst["coords"], inst["box_len"], inst["cutoff"])
    results.append([[int(a), int(b)] for a, b in pairs])
elapsed_ms = (time.perf_counter() - t0) * 1000.0
print(json.dumps({"elapsed_ms": elapsed_ms, "results": results}))
"""

LOC_PENALTY = 0.002


def make_instance(seed, n_atoms, box_len, cutoff):
    rng = random.Random(seed)
    coords = [
        [round(rng.uniform(0.0, box_len), 4),
         round(rng.uniform(0.0, box_len), 4),
         round(rng.uniform(0.0, box_len), 4)]
        for _ in range(n_atoms)
    ]
    return {"coords": coords, "box_len": float(box_len), "cutoff": float(cutoff)}


def ref_find_pairs(coords, box_len, cutoff):
    """Reference O(N^2) PBC minimum-image neighbor search."""
    n = len(coords)
    rc2 = cutoff * cutoff
    inv_box = 1.0 / box_len
    pairs = []
    for i in range(n - 1):
        xi, yi, zi = coords[i]
        for j in range(i + 1, n):
            xj, yj, zj = coords[j]
            dx = xj - xi
            dx -= box_len * round(dx * inv_box)
            dy = yj - yi
            dy -= box_len * round(dy * inv_box)
            dz = zj - zi
            dz -= box_len * round(dz * inv_box)
            if dx * dx + dy * dy + dz * dz < rc2:
                pairs.append((i, j))
    return pairs


def count_loc(src):
    return sum(1 for line in src.splitlines() if line.strip() and not line.strip().startswith("#"))


def emit(obj):
    print(json.dumps(obj, sort_keys=True))
    sys.stdout.flush()
    sys.exit(0)


def fail(reason, cell, with_feedback):
    emit({
        "passed": False,
        "primary_score": 0.0,
        "metrics": {},
        "cell_key": cell,
        "feedback": reason if with_feedback else None,
    })


def evaluate(specs, with_feedback, min_speedup):
    art = os.environ.get("EVOLVE_ARTIFACT_DIR")
    if not art:
        fail("EVOLVE_ARTIFACT_DIR not set", "verifier_error", with_feedback)
    wall = float(os.environ.get("EVOLVE_WALL_SECS", "15"))
    cand_timeout = max(2.0, wall - 2.0)

    path = os.path.join(art, "solution.py")
    if not os.path.isfile(path):
        fail("solution.py missing from artifact", "crash", with_feedback)
    with open(path, encoding="utf-8") as fh:
        loc = count_loc(fh.read())

    instances = [make_instance(s, n, box, rc) for (s, n, box, rc) in specs]

    # Measure reference O(N^2) baseline and ground truth in this process.
    _ = ref_find_pairs(instances[0]["coords"], instances[0]["box_len"], instances[0]["cutoff"])
    t_ref0 = time.perf_counter()
    expected = [
        set(ref_find_pairs(inst["coords"], inst["box_len"], inst["cutoff"]))
        for inst in instances
    ]
    ref_ms = max((time.perf_counter() - t_ref0) * 1000.0, 1e-3)

    env = {k: os.environ[k] for k in ("PATH", "SYSTEMROOT", "TEMP", "TMP", "HOME") if k in os.environ}
    env["PYTHONDONTWRITEBYTECODE"] = "1"
    try:
        proc = subprocess.run(
            [sys.executable, "-I", "-c", RUNNER],
            cwd=art,
            input=json.dumps({"instances": instances}),
            capture_output=True,
            text=True,
            timeout=cand_timeout,
            env=env,
        )
    except subprocess.TimeoutExpired:
        emit({"passed": False, "primary_score": 0.0, "timeout": True})

    if proc.returncode != 0:
        fail("candidate crashed:\n" + proc.stderr[-800:], "crash", with_feedback)
    try:
        out = json.loads(proc.stdout.strip().splitlines()[-1])
        cand_ms = max(float(out["elapsed_ms"]), 1e-3)
        results = out["results"]
        assert isinstance(results, list) and len(results) == len(instances)
    except Exception:  # noqa: BLE001
        fail("candidate produced malformed output", "crash", with_feedback)

    for idx, (inst, exp, got_list) in enumerate(zip(instances, expected, results)):
        n = len(inst["coords"])
        seen = set()
        for pair in got_list:
            if len(pair) != 2:
                fail(f"instance #{idx}: pair {pair} must have length 2", "invalid", with_feedback)
            a, b = pair[0], pair[1]
            if not (0 <= a < n and 0 <= b < n) or a == b:
                fail(f"instance #{idx}: invalid atom indices ({a}, {b}) for N={n}", "invalid", with_feedback)
            canon = (a, b) if a < b else (b, a)
            if canon in seen:
                fail(f"instance #{idx}: duplicate pair {canon}", "duplicate_pair", with_feedback)
            seen.add(canon)
        if seen != exp:
            missing = len(exp - seen)
            extra = len(seen - exp)
            fail(
                f"instance #{idx} (N={n}, box={inst['box_len']}, rc={inst['cutoff']}): "
                f"exactness mismatch: {missing} missing pairs, {extra} false positives "
                f"(expected {len(exp)}, got {len(seen)})",
                "wrong_pairs",
                with_feedback,
            )

    speedup = ref_ms / cand_ms
    score = round(speedup - LOC_PENALTY * loc, 6)
    speed_bin = min(int(math.log2(max(speedup, 0.25)) * 2 + 4), 15)
    loc_bin = min(loc // 12, 5)
    cell = f"spd_bin:{speed_bin}|loc_bin:{loc_bin}"
    feedback = None
    if with_feedback:
        feedback = (
            f"EXACT match on all {len(instances)} PBC boxes! "
            f"speedup={speedup:.2f}x (cand={cand_ms:.1f}ms vs ref_O(N^2)={ref_ms:.1f}ms), loc={loc}"
        )
    emit({
        "passed": speedup >= min_speedup,
        "primary_score": score,
        "metrics": {
            "speedup": round(speedup, 4),
            "cand_ms": round(cand_ms, 3),
            "ref_ms": round(ref_ms, 3),
            "loc": float(loc),
        },
        "cell_key": cell,
        "feedback": feedback,
    })
