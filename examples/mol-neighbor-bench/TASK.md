# Task: 3D PBC Molecular Neighbor-List Acceleration

Edit `solution.py`. `find_pairs(coords, box_len, cutoff)` receives:
- `coords`: list of `[x, y, z]` coordinates in `[0, box_len)` (300–900 atoms)
- `box_len`: cubic periodic box length (`float > 0`)
- `cutoff`: interaction cutoff radius (`0 < cutoff < box_len / 2`)

Return a list of all unique unordered pairs `(i, j)` (`0 <= i < j < len(coords)`) whose
3D periodic minimum-image distance is strictly `< cutoff`.

Scoring (higher is better):
- **Strict exactness gate**: any missing pair, false positive, or duplicate pair fails (`score = 0`).
- `speedup = reference_O_N2_ms / your_ms` (measured in the same process; `1.0` = baseline $O(N^2)$).
- `primary_score = speedup - 0.002 * loc` (`loc` counts non-blank, non-comment lines).
- Pure Python 3 standard library only; must also pass hidden Holdout boxes (including small
  `box_len / cutoff` ratios where naive 3x3x3 cell-list wrap-around can duplicate cells!).

Promising directions:
- 3D Spatial Cell-List / Linked-Cell decomposition (`n_cells = int(box_len / cutoff)`):
  fall back to $O(N^2)$ when `n_cells < 3` to avoid periodic cell-aliasing duplicates!
- Half-shell 13-neighbor cell stencil + intra-cell pairs (avoids checking each cell pair twice
  and avoids duplicate pairs without needing a set).
- Early axis rejection (`dx*dx >= rc2`) and fast local variable hoisting in Python inner loops.
