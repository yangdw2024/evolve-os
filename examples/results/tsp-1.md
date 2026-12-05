# Evolution Experiment Report: `tsp-1`

## Summary

| Metric | Value |
|---|---|
| Candidates recorded | 12 |
| Train marks / Holdout marks | 12 / 5 |
| Holdout blacklists (overfitting intercepted) | 0 |
| Holdout feedback leaks | 0 |
| MAP-Elites grid cells populated | 7 |
| LLM calls (settled / released / pending) | 11 / 0 / 0 |
| Patch format repairs (ok / failed) | 1 / 0 |
| Total settled cost | $0.050854 (50854 micro-USD) |
| Audit violations | 0 |
| Seed train score | 0.312681 |
| Best train score | **1.201423** (+0.888742) |
| Seed holdout score | 0.279397 |
| Best holdout score | **1.215537** (passed=true) |

## Model Usage & Cost Breakdown

| Model | Calls | Prompt Tokens | Completion Tokens | Cost (USD) | Cost (micro-USD) |
|---|---:|---:|---:|---:|---:|
| `claude-sonnet-5-5-medium` | 2 | 5672 | 854 | $0.029826 | 29826 |
| `gemini-3.8-flash-low` | 9 | 16844 | 6388 | $0.021028 | 21028 |

## Train Score Trajectory

| Eval # | Candidate | Passed | Train Score | Best Active So Far | Status |
|---:|---|---:|---:|---:|---|
| 1 | `tsp-1-seed-i0` | true | 0.312681 | 0.312681 | active |
| 2 | `tsp-1-seed-i1` | true | 0.312681 | 0.312681 | active |
| 3 | `tsp-1-i1-g0-39a78a07` | true | 1.194612 | 1.194612 | active |
| 4 | `tsp-1-i0-g0-cf485925` | true | 1.194612 | 1.194612 | active |
| 5 | `tsp-1-i1-g1-48e71ea6` | true | 1.197446 | 1.197446 | active |
| 6 | `tsp-1-i0-g1-b8f7522b` | true | 1.199646 | 1.199646 | active |
| 7 | `tsp-1-i1-g2-8d88cbfe` | true | 1.201423 | 1.201423 | active |
| 8 | `tsp-1-i1-g3-67c57be4` | true | 1.190198 | 1.201423 | active |
| 9 | `tsp-1-i0-g2-a7812206` | true | 1.199712 | 1.201423 | active |
| 10 | `tsp-1-i1-g4-eec10d3d` | true | 1.201041 | 1.201423 | active |
| 11 | `tsp-1-i0-g3-37731100` | true | 1.200130 | 1.201423 | active |
| 12 | `tsp-1-i0-g4-12e59093` | true | 1.199387 | 1.201423 | active |

## Holdout Gate Evaluations

| # | Candidate | Holdout Passed | Holdout Score | Final Status |
|---:|---|---:|---:|---|
| 1 | `tsp-1-seed-i0` | false | 0.279397 | active |
| 2 | `tsp-1-i1-g0-39a78a07` | true | 1.205598 | active |
| 3 | `tsp-1-i1-g1-48e71ea6` | true | 1.205976 | active |
| 4 | `tsp-1-i0-g1-b8f7522b` | true | 1.207955 | active |
| 5 | `tsp-1-i1-g2-8d88cbfe` | true | 1.215537 | active |

## Best Candidate Diff (`tsp-1-i1-g2-8d88cbfe` vs `tsp-1-seed-i0`)

```diff
--- a/solution.py
+++ b/solution.py
@@ -1,6 +1,62 @@
 def solve(points):
     """Return a visiting order for a closed tour over `points` (list of (x, y) tuples).
 
     Must return a permutation of range(len(points)). Shorter tours score higher.
     """
-    return list(range(len(points)))
+    n = len(points)
+    if n <= 3:
+        return list(range(n))
+
+    dists = [[((p1[0] - p2[0])**2 + (p1[1] - p2[1])**2)**0.5 for p2 in points] for p1 in points]
+
+    best_tour = None
+    best_len = float('inf')
+
+    for start in range(min(n, 12)):
+        unvisited = set(range(n))
+        curr = start
+        unvisited.remove(curr)
+        tour = [curr]
+        while unvisited:
+            curr = min(unvisited, key=lambda nxt: dists[curr][nxt])
+            unvisited.remove(curr)
+            tour.append(curr)
+
+        improved = True
+        while improved:
+            improved = False
+            for i in range(n - 1):
+                a, b = tour[i], tour[i + 1]
+                for j in range(i + 2, n if i > 0 else n - 1):
+                    c, d = tour[j], tour[(j + 1) % n]
+                    if dists[a][c] + dists[b][d] < dists[a][b] + dists[c][d] - 1e-9:
+                        tour[i + 1:j + 1] = reversed(tour[i + 1:j + 1])
+                        improved = True
+                        break
+                if improved:
+                    break
+
+            if not improved:
+                for i in range(n):
+                    p, v, q = tour[i - 1], tour[i], tour[(i + 1) % n]
+                    rem_gain = dists[p][v] + dists[v][q] - dists[p][q]
+                    for j in range(n - 1):
+                        c, d = tour[j], tour[(j + 1) % n]
+                        if c == v or d == v or c == p:
+                            continue
+                        ins_cost = dists[c][v] + dists[v][d] - dists[c][d]
+                        if ins_cost < rem_gain - 1e-9:
+                            tour.pop(i)
+                            ins_pos = tour.index(c) + 1
+                            tour.insert(ins_pos, v)
+                            improved = True
+                            break
+                    if improved:
+                        break
+
+        t_len = sum(dists[tour[i]][tour[(i + 1) % n]] for i in range(n))
+        if t_len < best_len:
+            best_len = t_len
+            best_tour = tour
+
+    return best_tour
```

