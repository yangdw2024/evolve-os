"""Train verifier: 4 cubic 3D PBC molecular boxes, diagnostic feedback enabled."""
import os
import sys

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from _bench import evaluate  # noqa: E402

# (seed, n_atoms, box_len, cutoff)
TRAIN_SPECS = [
    (101, 320, 22.0, 3.5),
    (102, 420, 25.0, 3.8),
    (103, 520, 28.0, 4.0),
    (104, 620, 30.0, 4.2),
]

evaluate(TRAIN_SPECS, with_feedback=True, min_speedup=0.2)
