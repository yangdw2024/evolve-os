# Evolution Experiment Report: `demo-1`

## Summary

| Metric | Value |
|---|---|
| Candidates recorded | 21 |
| Train marks / Holdout marks | 21 / 4 |
| Holdout blacklists (overfitting intercepted) | 1 |
| Holdout feedback leaks | 0 |
| MAP-Elites grid cells populated | 5 |
| LLM calls (settled / released / pending) | 24 / 3 / 0 |
| Patch format repairs (ok / failed) | 0 / 0 |
| Total settled cost | $0.016710 (16710 micro-USD) |
| Audit violations | 0 |
| Seed train score | 0.798000 |
| Best train score | **0.998000** (+0.200000) |
| Seed holdout score | 0.796005 |
| Best holdout score | **0.998000** (passed=true) |

## Model Usage & Cost Breakdown

| Model | Calls | Prompt Tokens | Completion Tokens | Cost (USD) | Cost (micro-USD) |
|---|---:|---:|---:|---:|---:|
| `mock-fast` | 17 | 9322 | 1253 | $0.002158 | 2158 |
| `mock-strong` | 7 | 3740 | 520 | $0.014552 | 14552 |

## Train Score Trajectory

| Eval # | Candidate | Passed | Train Score | Best Active So Far | Status |
|---:|---|---:|---:|---:|---|
| 1 | `demo-1-seed-i0` | true | 0.798000 | 0.798000 | active |
| 2 | `demo-1-seed-i1` | true | 0.798000 | 0.798000 | active |
| 3 | `demo-1-i1-g0-41a5a3d9` | true | 0.933000 | 0.933000 | active |
| 4 | `demo-1-i0-g0-7c8296ae` | true | 0.998000 | 0.933000 | blacklisted |
| 5 | `demo-1-i1-g1-6dd7e436` | true | 0.998000 | 0.998000 | active |
| 6 | `demo-1-i1-g2-8258dd7a` | true | 0.998000 | 0.998000 | active |
| 7 | `demo-1-i1-g3-56edb363` | true | 0.998000 | 0.998000 | active |
| 8 | `demo-1-i0-g2-5e6f7857` | true | 0.933000 | 0.998000 | active |
| 9 | `demo-1-i1-g4-6c8a8f44` | true | 0.998000 | 0.998000 | active |
| 10 | `demo-1-i0-g3-c109a8d6` | true | 0.998000 | 0.998000 | active |
| 11 | `demo-1-i1-g5-5872aa6a` | true | 0.998000 | 0.998000 | active |
| 12 | `demo-1-i0-g4-c4df2067` | true | 0.998000 | 0.998000 | active |
| 13 | `demo-1-i1-g6-1920eaf8` | true | 0.998000 | 0.998000 | active |
| 14 | `demo-1-i0-g5-5a61fb88` | true | 0.995000 | 0.998000 | active |
| 15 | `demo-1-i1-g7-318fd591` | true | 0.998000 | 0.998000 | active |
| 16 | `demo-1-i0-g6-41366d76` | true | 0.998000 | 0.998000 | active |
| 17 | `demo-1-i1-g8-fc7a9652` | true | 0.998000 | 0.998000 | active |
| 18 | `demo-1-i0-g7-8dda4f60` | true | 0.998000 | 0.998000 | active |
| 19 | `demo-1-i1-g9-cd2d8f81` | true | 0.998000 | 0.998000 | active |
| 20 | `demo-1-i0-g8-1bf52cd0` | true | 0.998000 | 0.998000 | active |
| 21 | `demo-1-i0-g9-02cab8ea` | true | 0.998000 | 0.998000 | active |

## Holdout Gate Evaluations

| # | Candidate | Holdout Passed | Holdout Score | Final Status |
|---:|---|---:|---:|---|
| 1 | `demo-1-seed-i0` | true | 0.796005 | active |
| 2 | `demo-1-i1-g0-41a5a3d9` | true | 0.930668 | active |
| 3 | `demo-1-i0-g0-7c8296ae` | false | 0.598998 | blacklisted |
| 4 | `demo-1-i1-g1-6dd7e436` | true | 0.998000 | active |

## Best Candidate Diff (`demo-1-i1-g1-6dd7e436` vs `demo-1-seed-i0`)

```diff
--- a/solution.py
+++ b/solution.py
@@ -1,3 +1,3 @@
 def classify(n):
     # Decide whether integer n is "special". Improve this heuristic.
-    return n % 3 == 0
+    return (n % 3 == 0) != (n % 5 == 0)
```

