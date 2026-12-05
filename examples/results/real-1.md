# Evolution Experiment Report: `real-1`

## Summary

| Metric | Value |
|---|---|
| Candidates recorded | 12 |
| Train marks / Holdout marks | 12 / 3 |
| Holdout blacklists (overfitting intercepted) | 0 |
| Holdout feedback leaks | 0 |
| MAP-Elites grid cells populated | 4 |
| LLM calls (settled / released / pending) | 10 / 0 / 0 |
| Patch format repairs (ok / failed) | 0 / 0 |
| Total settled cost | $0.037807 (37807 micro-USD) |
| Audit violations | 0 |
| Seed train score | 0.798000 |
| Best train score | **0.999000** (+0.201000) |
| Seed holdout score | 0.796005 |
| Best holdout score | **0.999000** (passed=true) |

## Model Usage & Cost Breakdown

| Model | Calls | Prompt Tokens | Completion Tokens | Cost (USD) | Cost (micro-USD) |
|---|---:|---:|---:|---:|---:|
| `claude-sonnet-5-5-medium` | 4 | 3582 | 880 | $0.023946 | 23946 |
| `gemini-3.8-flash-low` | 6 | 3450 | 5129 | $0.013861 | 13861 |

## Train Score Trajectory

| Eval # | Candidate | Passed | Train Score | Best Active So Far | Status |
|---:|---|---:|---:|---:|---|
| 1 | `real-1-seed-i0` | true | 0.798000 | 0.798000 | active |
| 2 | `real-1-seed-i1` | true | 0.798000 | 0.798000 | active |
| 3 | `real-1-i0-g0-c4de103e` | true | 0.998000 | 0.998000 | active |
| 4 | `real-1-i1-g0-7b0d3ce8` | true | 0.998000 | 0.998000 | active |
| 5 | `real-1-i0-g1-ed442e5c` | true | 0.998000 | 0.998000 | active |
| 6 | `real-1-i0-g2-a01f2514` | true | 0.998000 | 0.998000 | active |
| 7 | `real-1-i0-g3-c978994d` | true | 0.998000 | 0.998000 | active |
| 8 | `real-1-i0-g4-79f4a724` | true | 0.998000 | 0.998000 | active |
| 9 | `real-1-i1-g1-72048c98` | true | 0.998000 | 0.998000 | active |
| 10 | `real-1-i1-g2-e4edf7a8` | true | 0.998000 | 0.998000 | active |
| 11 | `real-1-i1-g3-ff91a26e` | true | 0.998000 | 0.998000 | active |
| 12 | `real-1-i1-g4-4c95bc79` | true | 0.999000 | 0.999000 | active |

## Holdout Gate Evaluations

| # | Candidate | Holdout Passed | Holdout Score | Final Status |
|---:|---|---:|---:|---|
| 1 | `real-1-seed-i0` | true | 0.796005 | active |
| 2 | `real-1-i0-g0-c4de103e` | true | 0.998000 | active |
| 3 | `real-1-i1-g4-4c95bc79` | true | 0.999000 | active |

## Best Candidate Diff (`real-1-i1-g4-4c95bc79` vs `real-1-seed-i0`)

```diff
--- a/solution.py
+++ b/solution.py
@@ -1,3 +1,1 @@
-def classify(n):
-    # Decide whether integer n is "special". Improve this heuristic.
-    return n % 3 == 0
+def classify(n): return (n % 3 == 0) ^ (n % 5 == 0)
```

