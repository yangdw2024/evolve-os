//! Markdown experiment report generator (`evolve report --run-id ...`).

use crate::money::format_usd;
use crate::prompt::payload_files;
use ledger_sqlite::RunReportData;

/// Minimal line-level unified-style diff between two file texts (zero extra dependencies).
pub fn simple_unified_diff(path: &str, old: &str, new: &str) -> String {
    let old_lines: Vec<&str> = old.lines().collect();
    let new_lines: Vec<&str> = new.lines().collect();
    if old_lines == new_lines {
        return format!("--- a/{path}\n+++ b/{path}\n(no changes)\n");
    }
    // LCS table for clean, exact line diffs on typical algorithm files (< 1000 lines).
    let (m, n) = (old_lines.len(), new_lines.len());
    let mut dp = vec![vec![0usize; n + 1]; m + 1];
    for i in (0..m).rev() {
        for j in (0..n).rev() {
            dp[i][j] = if old_lines[i] == new_lines[j] {
                dp[i + 1][j + 1] + 1
            } else {
                dp[i + 1][j].max(dp[i][j + 1])
            };
        }
    }
    let mut out = format!("--- a/{path}\n+++ b/{path}\n@@ -1,{m} +1,{n} @@\n");
    let (mut i, mut j) = (0, 0);
    while i < m && j < n {
        if old_lines[i] == new_lines[j] {
            out.push_str(&format!(" {}\n", old_lines[i]));
            i += 1;
            j += 1;
        } else if dp[i + 1][j] >= dp[i][j + 1] {
            out.push_str(&format!("-{}\n", old_lines[i]));
            i += 1;
        } else {
            out.push_str(&format!("+{}\n", new_lines[j]));
            j += 1;
        }
    }
    while i < m {
        out.push_str(&format!("-{}\n", old_lines[i]));
        i += 1;
    }
    while j < n {
        out.push_str(&format!("+{}\n", new_lines[j]));
        j += 1;
    }
    out
}

pub fn render_markdown(data: &RunReportData) -> String {
    let a = &data.audit;
    let mut md = format!("# Evolution Experiment Report: `{}`\n\n", data.run_id);

    md.push_str("## Summary\n\n");
    md.push_str("| Metric | Value |\n|---|---|\n");
    md.push_str(&format!("| Candidates recorded | {} |\n", a.candidates_total));
    md.push_str(&format!("| Train marks / Holdout marks | {} / {} |\n", a.marks_train, a.marks_holdout));
    md.push_str(&format!("| Holdout blacklists (overfitting intercepted) | {} |\n", a.candidates_blacklisted));
    md.push_str(&format!("| Holdout feedback leaks | {} |\n", a.holdout_marks_with_feedback));
    md.push_str(&format!("| MAP-Elites grid cells populated | {} |\n", a.grid_rows));
    md.push_str(&format!("| LLM calls (settled / released / pending) | {} / {} / {} |\n",
        a.settled_reservations, a.released_reservations, a.pending_reservations));
    md.push_str(&format!("| Patch format repairs (ok / failed) | {} / {} |\n",
        a.patch_repairs_ok, a.patch_repairs_failed));
    md.push_str(&format!("| Total settled cost | {} ({} micro-USD) |\n",
        format_usd(a.llm_spent_micro_usd), a.llm_spent_micro_usd));
    md.push_str(&format!("| Audit violations | {} |\n", a.violations.len()));

    if let (Some(seed), Some(best)) = (&data.seed, &data.best) {
        let delta = best.train_score - seed.train_score;
        md.push_str(&format!("| Seed train score | {:.6} |\n", seed.train_score));
        md.push_str(&format!("| Best train score | **{:.6}** ({:+.6}) |\n", best.train_score, delta));
        if let Some(hs) = seed.holdout_score {
            md.push_str(&format!("| Seed holdout score | {:.6} |\n", hs));
        }
        if let Some(hb) = best.holdout_score {
            md.push_str(&format!(
                "| Best holdout score | **{:.6}** (passed={}) |\n",
                hb,
                best.holdout_passed.unwrap_or(false)
            ));
        }
    }
    md.push('\n');

    if !a.llm_by_model.is_empty() {
        md.push_str("## Model Usage & Cost Breakdown\n\n");
        md.push_str("| Model | Calls | Prompt Tokens | Completion Tokens | Cost (USD) | Cost (micro-USD) |\n");
        md.push_str("|---|---:|---:|---:|---:|---:|\n");
        for (model, (calls, pt, ct, cost)) in &a.llm_by_model {
            md.push_str(&format!(
                "| `{model}` | {calls} | {pt} | {ct} | {} | {cost} |\n",
                format_usd(*cost)
            ));
        }
        md.push('\n');
    }

    if !a.score_curve.is_empty() {
        md.push_str("## Train Score Trajectory\n\n");
        md.push_str("| Eval # | Candidate | Passed | Train Score | Best Active So Far | Status |\n");
        md.push_str("|---:|---|---:|---:|---:|---|\n");
        for (idx, pt) in a.score_curve.iter().enumerate() {
            md.push_str(&format!(
                "| {} | `{}` | {} | {:.6} | {:.6} | {} |\n",
                idx + 1,
                pt.candidate_id,
                pt.passed,
                pt.primary_score,
                pt.best_so_far,
                pt.status
            ));
        }
        md.push('\n');
    }

    if !data.holdout_curve.is_empty() {
        md.push_str("## Holdout Gate Evaluations\n\n");
        md.push_str("| # | Candidate | Holdout Passed | Holdout Score | Final Status |\n");
        md.push_str("|---:|---|---:|---:|---|\n");
        for (idx, h) in data.holdout_curve.iter().enumerate() {
            md.push_str(&format!(
                "| {} | `{}` | {} | {:.6} | {} |\n",
                idx + 1,
                h.candidate_id,
                h.passed,
                h.primary_score,
                h.status
            ));
        }
        md.push('\n');
    }

    if let (Some(seed), Some(best)) = (&data.seed, &data.best) {
        md.push_str(&format!("## Best Candidate Diff (`{}` vs `{}`)\n\n", best.candidate_id, seed.candidate_id));
        let seed_files = payload_files(&seed.payload);
        let best_files = payload_files(&best.payload);
        for (path, new_src) in &best_files {
            let old_src = seed_files.get(path).map(String::as_str).unwrap_or("");
            md.push_str("```diff\n");
            md.push_str(&simple_unified_diff(path, old_src, new_src));
            md.push_str("```\n\n");
        }
    }

    if !a.violations.is_empty() {
        md.push_str("## Audit Violations\n\n");
        for v in &a.violations {
            md.push_str(&format!("- {v}\n"));
        }
        md.push('\n');
    }
    md
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unified_diff_marks_additions_and_deletions() {
        let d = simple_unified_diff("solution.py", "a\nb\nc\n", "a\nx\nc\nd\n");
        assert!(d.contains("-b\n"), "{d}");
        assert!(d.contains("+x\n"), "{d}");
        assert!(d.contains("+d\n"), "{d}");
    }
}
