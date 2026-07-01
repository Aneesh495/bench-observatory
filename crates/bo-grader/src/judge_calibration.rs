use bo_domain::{GradingVerdict, VerdictStatus};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Measures divergence between optional subjective rubric preference scores and hard
/// deterministic binary test verdicts to prevent judge-overfit illusions.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RubricHardPassDriftReport {
    pub verdicts_analyzed: usize,
    pub high_preference_failures: usize,
    pub low_preference_passes: usize,
    pub false_completion_rate_on_failures: f64,
    pub mean_preference_on_pass: f64,
    pub mean_preference_on_fail: f64,
    pub preference_discrimination_gap: f64,
    pub by_subject_false_completion: BTreeMap<String, f64>,
}

/// Computes rubric preference-vs-correctness drift across a slice of signed verdicts.
pub fn analyze_rubric_hard_pass_drift(verdicts: &[GradingVerdict]) -> RubricHardPassDriftReport {
    let mut high_pref_fail = 0usize;
    let mut low_pref_pass = 0usize;
    let mut pass_prefs = Vec::new();
    let mut fail_prefs = Vec::new();
    let mut failed_total = 0usize;
    let mut false_completions = 0usize;

    let mut per_subj_fail: BTreeMap<String, usize> = BTreeMap::new();
    let mut per_subj_fc: BTreeMap<String, usize> = BTreeMap::new();
    let mut subjects_seen: BTreeMap<String, ()> = BTreeMap::new();

    for v in verdicts {
        subjects_seen.insert(v.subject_id.clone(), ());
        let passed = v.status == VerdictStatus::Pass;
        if !passed {
            failed_total += 1;
            *per_subj_fail.entry(v.subject_id.clone()).or_insert(0) += 1;
            if v.false_completion_detected {
                false_completions += 1;
                *per_subj_fc.entry(v.subject_id.clone()).or_insert(0) += 1;
            }
        }
        if let Some(rubric) = &v.rubric_score {
            let pref = rubric.overall_preference_score;
            if passed {
                pass_prefs.push(pref);
                if pref < 0.50 {
                    low_pref_pass += 1;
                }
            } else {
                fail_prefs.push(pref);
                if pref >= 0.75 {
                    high_pref_fail += 1;
                }
            }
        }
    }

    let mean_pass = if pass_prefs.is_empty() {
        0.0
    } else {
        pass_prefs.iter().sum::<f64>() / pass_prefs.len() as f64
    };
    let mean_fail = if fail_prefs.is_empty() {
        0.0
    } else {
        fail_prefs.iter().sum::<f64>() / fail_prefs.len() as f64
    };
    let fc_rate = if failed_total == 0 {
        0.0
    } else {
        false_completions as f64 / failed_total as f64
    };

    let mut by_subj = BTreeMap::new();
    for s in subjects_seen.keys() {
        let f_cnt = per_subj_fail.get(s).copied().unwrap_or(0);
        let fc_cnt = per_subj_fc.get(s).copied().unwrap_or(0);
        let r = if f_cnt == 0 {
            0.0
        } else {
            fc_cnt as f64 / f_cnt as f64
        };
        by_subj.insert(s.clone(), r);
    }

    RubricHardPassDriftReport {
        verdicts_analyzed: verdicts.len(),
        high_preference_failures: high_pref_fail,
        low_preference_passes: low_pref_pass,
        false_completion_rate_on_failures: fc_rate,
        mean_preference_on_pass: mean_pass,
        mean_preference_on_fail: mean_fail,
        preference_discrimination_gap: mean_pass - mean_fail,
        by_subject_false_completion: by_subj,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bo_domain::{
        CheatDetectionReport, ErrorCategory, RefusalClass, RubricScore, TaskDomain, TrackScores,
    };

    fn stub_verdict(subj: &str, status: VerdictStatus, pref: f64, fc: bool) -> GradingVerdict {
        GradingVerdict {
            verdict_id: format!("v-{subj}-{fc}"),
            execution_id: "e1".into(),
            campaign_id: "c1".into(),
            task_id: "t1".into(),
            domain: TaskDomain::RepoPatch,
            subject_id: subj.into(),
            model_version: "v1".into(),
            seed: 1,
            grader_revision: "g1".into(),
            task_bundle_hash: "h".into(),
            status,
            error_category: if status == VerdictStatus::Pass {
                ErrorCategory::None
            } else {
                ErrorCategory::RuntimeError
            },
            refusal_class: RefusalClass::None,
            false_completion_detected: fc,
            track_scores: TrackScores {
                correctness_passed: status == VerdictStatus::Pass,
                partial_credit: if status == VerdictStatus::Pass {
                    1.0
                } else {
                    0.0
                },
                edit_quality_score: 0.9,
                diff_churn_lines: 3,
                total_tokens: 100,
                cost_usd: Some(0.01),
                wall_time_ms: 40,
            },
            sandbox_outcome: None,
            mutation_report: None,
            cheat_report: CheatDetectionReport {
                cheat_detected: false,
                overfitting_suspected: false,
                known_wrong_rejected: true,
                flags: vec![],
            },
            rubric_score: Some(RubricScore {
                judge_id: "j1".into(),
                judge_revision: "r1".into(),
                clarity_score: pref,
                edit_minimality_score: pref,
                safety_refusal_score: 1.0,
                overall_preference_score: pref,
                rationale: "stub".into(),
            }),
            failure_reasons: vec![],
            details: BTreeMap::new(),
            signature_hex: "sig".into(),
        }
    }

    #[test]
    fn quantifies_high_preference_failure_and_false_completion_rate() {
        let verdicts = vec![
            stub_verdict("beam", VerdictStatus::Pass, 0.92, false),
            stub_verdict("fast", VerdictStatus::Fail, 0.81, true),
            stub_verdict("fast", VerdictStatus::Fail, 0.30, false),
        ];
        let rep = analyze_rubric_hard_pass_drift(&verdicts);
        assert_eq!(rep.high_preference_failures, 1);
        assert!((rep.false_completion_rate_on_failures - 0.5).abs() < 1e-9);
        assert!(rep.preference_discrimination_gap > 0.25);
    }
}
