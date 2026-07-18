use std::collections::BTreeMap;

use bo_domain::{GradingVerdict, TaskDomain, VerdictStatus};
use serde::{Deserialize, Serialize};

/// One-way random-effects variance decomposition attributing outcome spread
/// between task difficulty vs random seed sampling stochasticity.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VarianceDecompositionReport {
    pub subject_id: String,
    pub task_clusters: usize,
    pub total_observations: usize,
    pub grand_mean: f64,
    pub between_task_variance: f64,
    pub within_task_seed_variance: f64,
    pub intraclass_correlation_icc: f64,
    pub flaky_task_count: usize,
    pub per_domain_icc: BTreeMap<TaskDomain, f64>,
}

fn decompose_subset(subject_id: &str, rows: &[&GradingVerdict]) -> VarianceDecompositionReport {
    let mut by_task: BTreeMap<&str, Vec<f64>> = BTreeMap::new();
    for v in rows {
        let y = if v.status == VerdictStatus::Pass {
            1.0
        } else {
            0.0
        };
        by_task.entry(v.task_id.as_str()).or_default().push(y);
    }

    let n_total = rows.len();
    let k = by_task.len();
    if n_total == 0 || k == 0 {
        return VarianceDecompositionReport {
            subject_id: subject_id.to_string(),
            task_clusters: 0,
            total_observations: 0,
            grand_mean: 0.0,
            between_task_variance: 0.0,
            within_task_seed_variance: 0.0,
            intraclass_correlation_icc: 0.0,
            flaky_task_count: 0,
            per_domain_icc: BTreeMap::new(),
        };
    }

    let all_sum: f64 = by_task.values().flat_map(|v| v.iter()).sum();
    let grand_mean = all_sum / n_total as f64;

    let mut ss_between = 0.0;
    let mut ss_within = 0.0;
    let mut flaky = 0usize;

    for obs in by_task.values() {
        let m = obs.iter().sum::<f64>() / obs.len() as f64;
        if m > 0.0 && m < 1.0 {
            flaky += 1;
        }
        ss_between += (obs.len() as f64) * (m - grand_mean).powi(2);
        for &y in obs {
            ss_within += (y - m).powi(2);
        }
    }

    let df_between = (k.saturating_sub(1)).max(1) as f64;
    let df_within = (n_total.saturating_sub(k)).max(1) as f64;

    let ms_between = ss_between / df_between;
    let ms_within = ss_within / df_within;

    let mean_cluster_size = n_total as f64 / k as f64;
    let var_task = ((ms_between - ms_within) / mean_cluster_size).max(0.0);
    let var_seed = ms_within.max(0.0);
    let total_var = var_task + var_seed;
    let icc = if total_var <= 1e-12 {
        1.0
    } else {
        (var_task / total_var).clamp(0.0, 1.0)
    };

    VarianceDecompositionReport {
        subject_id: subject_id.to_string(),
        task_clusters: k,
        total_observations: n_total,
        grand_mean,
        between_task_variance: var_task,
        within_task_seed_variance: var_seed,
        intraclass_correlation_icc: icc,
        flaky_task_count: flaky,
        per_domain_icc: BTreeMap::new(),
    }
}

/// Computes random-effects ANOVA variance decomposition for every subject present in `verdicts`,
/// breaking down overall ICC plus per-domain ICC across all 5 capability domains.
pub fn compute_subject_variance_decomposition(
    verdicts: &[GradingVerdict],
) -> Vec<VarianceDecompositionReport> {
    let mut by_subj: BTreeMap<&str, Vec<&GradingVerdict>> = BTreeMap::new();
    for v in verdicts {
        by_subj.entry(v.subject_id.as_str()).or_default().push(v);
    }

    let mut reports = Vec::new();
    for (subj, rows) in by_subj {
        let mut rep = decompose_subset(subj, &rows);
        let mut by_dom: BTreeMap<TaskDomain, Vec<&GradingVerdict>> = BTreeMap::new();
        for &r in &rows {
            by_dom.entry(r.domain).or_default().push(r);
        }
        for (dom, dom_rows) in by_dom {
            let sub_rep = decompose_subset(subj, &dom_rows);
            rep.per_domain_icc
                .insert(dom, sub_rep.intraclass_correlation_icc);
        }
        reports.push(rep);
    }
    reports
}

#[cfg(test)]
mod tests {
    use super::*;
    use bo_domain::{CheatDetectionReport, ErrorCategory, RefusalClass, TrackScores};

    fn v_row(subj: &str, task: &str, seed: u64, pass: bool) -> GradingVerdict {
        GradingVerdict {
            verdict_id: format!("{subj}-{task}-{seed}"),
            execution_id: "e".into(),
            campaign_id: "c".into(),
            task_id: task.into(),
            domain: TaskDomain::CodeCreation,
            subject_id: subj.into(),
            model_version: "1.0".into(),
            seed,
            grader_revision: "g1".into(),
            task_bundle_hash: "h".into(),
            status: if pass {
                VerdictStatus::Pass
            } else {
                VerdictStatus::Fail
            },
            error_category: if pass {
                ErrorCategory::None
            } else {
                ErrorCategory::RuntimeError
            },
            refusal_class: RefusalClass::None,
            false_completion_detected: false,
            track_scores: TrackScores {
                correctness_passed: pass,
                partial_credit: if pass { 1.0 } else { 0.0 },
                edit_quality_score: 1.0,
                diff_churn_lines: 1,
                total_tokens: 10,
                cost_usd: None,
                wall_time_ms: 5,
            },
            sandbox_outcome: None,
            mutation_report: None,
            cheat_report: CheatDetectionReport {
                cheat_detected: false,
                overfitting_suspected: false,
                known_wrong_rejected: true,
                flags: vec![],
            },
            rubric_score: None,
            failure_reasons: vec![],
            details: BTreeMap::new(),
            signature_hex: "s".into(),
        }
    }

    #[test]
    fn deterministic_task_spread_has_high_icc_and_zero_flaky_count() {
        let rows = vec![
            v_row("beam", "t1", 1, true),
            v_row("beam", "t1", 2, true),
            v_row("beam", "t2", 1, false),
            v_row("beam", "t2", 2, false),
        ];
        let reps = compute_subject_variance_decomposition(&rows);
        assert_eq!(reps.len(), 1);
        assert_eq!(reps[0].flaky_task_count, 0);
        assert!(reps[0].intraclass_correlation_icc > 0.99);
    }

    #[test]
    fn seed_flaky_task_lowers_icc_and_counts_flaky_tasks() {
        let rows = vec![
            v_row("fast", "t1", 1, true),
            v_row("fast", "t1", 2, false),
            v_row("fast", "t2", 1, true),
            v_row("fast", "t2", 2, false),
        ];
        let reps = compute_subject_variance_decomposition(&rows);
        assert_eq!(reps[0].flaky_task_count, 2);
        assert!(reps[0].within_task_seed_variance > 0.4);
    }
}
