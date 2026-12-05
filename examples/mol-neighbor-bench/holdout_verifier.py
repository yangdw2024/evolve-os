"""Holdout verifier: disjoint 3D PBC boxes including larger N and edge-case box/cutoff ratios."""
import os
import sys

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from _bench import evaluate  # noqa: E402

# Includes box_len / cutoff < 3.0 (seed 2004) to catch buggy cell-list wrap-around aliasing!
HOLDOUT_SPECS = [
    (2001, 450, 26.0, 3.7),
    (2002, 650, 32.0, 4.1),
    (2003, 800, 36.0, 4.3),
    (2004, 260, 10.0, 3.6),
]

evaluate(HOLDOUT_SPECS, with_feedback=False, min_speedup=0.4)
