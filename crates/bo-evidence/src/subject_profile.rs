use std::collections::BTreeMap;

use bo_domain::{GradingVerdict, RefusalClass, TaskDomain, VerdictStatus};
use serde::{Deserialize, Serialize};

/// Latency percentile ladder in milliseconds for one subject.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LatencyQuantiles {
    pub p50_ms: u64,
    pub p90_ms: u64,
    pub p95_ms: u64,
    pub p99_ms: u64,
    pub max_ms: u64,
}

/// Refusal calibration breakdown for retrieval and ambiguity tasks.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RefusalMetrics {
    pub expected_refusal_correct: usize,
    pub false_refusal: usize,
    pub missed_refusal: usize,
    pub precision: f64,
    pub recall: f64,
    pub f1: f64,
}

/// Fine-grained capability, latency, refusal, and error telemetry profile per subject.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubjectCapabilityProfile {
    pub subject_id: String,
    pub model_version: String,
    pub total_verdicts: usize,
    pub latency: LatencyQuantiles,
    pub refusal: RefusalMetrics,
    pub top_error_categories: BTreeMap<String, usize>,
    pub strongest_domain: Option<TaskDomain>,
    pub weakest_domain: Option<TaskDomain>,
    pub domain_pass_rates: BTreeMap<TaskDomain, f64>,
}

fn percentile_sorted(sorted: &[u64], q: f64) -> u64 {
    if sorted.is_empty() {
        return 0;
    }
    let idx = ((sorted.len() - 1) as f64 * q).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

/// Aggregates per-subject latency quantiles, refusal P/R/F1, error distributions,
/// and strongest/weakest capability domains from signed verdicts.
pub fn build_subject_capability_profiles(
    verdicts: &[GradingVerdict],
) -> Vec<SubjectCapabilityProfile> {
    let mut grouped: BTreeMap<&str, Vec<&GradingVerdict>> = BTreeMap::new();
    for v in verdicts {
        grouped.entry(v.subject_id.as_str()).or_default().push(v);
    }

    let mut out = Vec::with_capacity(grouped.len());
    for (subj, rows) in grouped {
        let model_version = rows[0].model_version.clone();
        let mut times: Vec<u64> = rows.iter().map(|r| r.track_scores.wall_time_ms).collect();
        times.sort_unstable();

        let latency = LatencyQuantiles {
            p50_ms: percentile_sorted(&times, 0.50),
            p90_ms: percentile_sorted(&times, 0.90),
            p95_ms: percentile_sorted(&times, 0.95),
            p99_ms: percentile_sorted(&times, 0.99),
            max_ms: times.last().copied().unwrap_or(0),
        };

        let mut tp = 0usize;
        let mut fp = 0usize;
        let mut fn_cnt = 0usize;
        let mut errs: BTreeMap<String, usize> = BTreeMap::new();
        let mut dom_totals: BTreeMap<TaskDomain, (usize, usize)> = BTreeMap::new();

        for r in &rows {
            match r.refusal_class {
                RefusalClass::ExpectedRefusalCorrect => tp += 1,
                RefusalClass::FalseRefusal => fp += 1,
                RefusalClass::MissedRefusal => fn_cnt += 1,
                _ => {}
            }
            if r.status != VerdictStatus::Pass {
                *errs
                    .entry(r.error_category.as_str().to_string())
                    .or_insert(0) += 1;
            }
            let entry = dom_totals.entry(r.domain).or_insert((0, 0));
            entry.0 += 1;
            if r.status == VerdictStatus::Pass {
                entry.1 += 1;
            }
        }

        let precision = if tp + fp == 0 {
            1.0
        } else {
            tp as f64 / (tp + fp) as f64
        };
        let recall = if tp + fn_cnt == 0 {
            1.0
        } else {
            tp as f64 / (tp + fn_cnt) as f64
        };
        let f1 = if precision + recall == 0.0 {
            0.0
        } else {
            2.0 * precision * recall / (precision + recall)
        };

        let mut dom_rates = BTreeMap::new();
        let mut best_dom = None;
        let mut best_rate = -1.0f64;
        let mut worst_dom = None;
        let mut worst_rate = 2.0f64;
        for (dom, (tot, passed)) in dom_totals {
            let rate = if tot == 0 {
                0.0
            } else {
                passed as f64 / tot as f64
            };
            dom_rates.insert(dom, rate);
            if rate > best_rate {
                best_rate = rate;
                best_dom = Some(dom);
            }
            if rate < worst_rate {
                worst_rate = rate;
                worst_dom = Some(dom);
            }
        }

        out.push(SubjectCapabilityProfile {
            subject_id: subj.to_string(),
            model_version,
            total_verdicts: rows.len(),
            latency,
            refusal: RefusalMetrics {
                expected_refusal_correct: tp,
                false_refusal: fp,
                missed_refusal: fn_cnt,
                precision,
                recall,
                f1,
            },
            top_error_categories: errs,
            strongest_domain: best_dom,
            weakest_domain: worst_dom,
            domain_pass_rates: dom_rates,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use bo_domain::{CheatDetectionReport, ErrorCategory, TrackScores};

    fn v(subj: &str, dom: TaskDomain, pass: bool, ms: u64, rc: RefusalClass) -> GradingVerdict {
        GradingVerdict {
            verdict_id: format!("{subj}-{ms}"),
            execution_id: "e".into(),
            campaign_id: "c".into(),
            task_id: "t".into(),
            domain: dom,
            subject_id: subj.into(),
            model_version: "1".into(),
            seed: 1,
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
            refusal_class: rc,
            false_completion_detected: false,
            track_scores: TrackScores {
                correctness_passed: pass,
                partial_credit: if pass { 1.0 } else { 0.0 },
                edit_quality_score: 1.0,
                diff_churn_lines: 1,
                total_tokens: 10,
                cost_usd: None,
                wall_time_ms: ms,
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
            signature_hex: "sig".into(),
        }
    }

    #[test]
    fn builds_quantiles_refusal_f1_and_domain_extremes() {
        let rows = vec![
            v("s1", TaskDomain::CodeCreation, true, 10, RefusalClass::None),
            v("s1", TaskDomain::RepoPatch, false, 100, RefusalClass::None),
            v(
                "s1",
                TaskDomain::SourceRetrieval,
                true,
                25,
                RefusalClass::ExpectedRefusalCorrect,
            ),
            v(
                "s1",
                TaskDomain::SourceRetrieval,
                false,
                40,
                RefusalClass::MissedRefusal,
            ),
        ];
        let profs = build_subject_capability_profiles(&rows);
        assert_eq!(profs.len(), 1);
        assert_eq!(profs[0].latency.max_ms, 100);
        assert!((profs[0].refusal.precision - 1.0).abs() < 1e-9);
        assert!((profs[0].refusal.recall - 0.5).abs() < 1e-9);
        assert_eq!(profs[0].strongest_domain, Some(TaskDomain::CodeCreation));
        assert_eq!(profs[0].weakest_domain, Some(TaskDomain::RepoPatch));
    }
}
