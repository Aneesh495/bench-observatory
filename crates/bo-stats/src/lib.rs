pub mod bootstrap_diff;
pub mod calibration;
pub mod cost_pareto;
pub mod irt;
pub mod mixed_effects;
pub mod pareto;
pub mod power;
pub mod sequential;
pub mod stats;
pub mod stratified;

pub use bootstrap_diff::{PairedEffectSizeReport, compute_paired_effect_size};
pub use calibration::{CalibrationBin, SubjectCalibrationSummary, compute_calibration_report};
pub use cost_pareto::{ParetoEfficiencyRow, evaluate_pareto_efficiency};
pub use irt::{
    IrtDiagnosticReport, SubjectAbilityEstimate, TaskItemParameters, fit_irt_diagnostics,
};
pub use mixed_effects::{VarianceDecompositionReport, compute_subject_variance_decomposition};
pub use pareto::{ParetoPoint, ParetoReport, analyze_pareto_frontier};
pub use power::{AdjustedPairedTest, analyze_paired_power_and_fdr};
pub use sequential::{SequentialDecision, evaluate_sequential_sprt};
pub use stats::{bootstrap_mean_ci, summarize_campaign, unbiased_pass_at_k, wilson_ci_95};
pub use stratified::{
    ClusteredDeltaResult, VarianceDecomposition, cluster_bootstrap_comparison,
    decompose_subject_variance,
};

#[cfg(test)]
mod tests {
    use super::*;
    use bo_domain::{
        CheatDetectionReport, ErrorCategory, GradingVerdict, RefusalClass, TaskDomain, TrackScores,
        VerdictStatus,
    };
    use std::collections::BTreeMap;

    #[test]
    fn unbiased_pass_at_k_matches_humaneval_formula() {
        assert!((unbiased_pass_at_k(5, 0, 1) - 0.0).abs() < 1e-12);
        assert!((unbiased_pass_at_k(5, 5, 1) - 1.0).abs() < 1e-12);
        assert!((unbiased_pass_at_k(4, 2, 1) - 0.5).abs() < 1e-12);
        assert!((unbiased_pass_at_k(4, 2, 2) - (5.0 / 6.0)).abs() < 1e-12);
        assert!((unbiased_pass_at_k(4, 2, 3) - 1.0).abs() < 1e-12);
    }

    #[test]
    fn wilson_and_bootstrap_bounds_are_valid() {
        let w = wilson_ci_95(50.0, 100);
        assert!(w.lower > 0.39 && w.lower < 0.50);
        assert!(w.upper > 0.50 && w.upper < 0.61);

        let b = bootstrap_mean_ci(&[0.0, 1.0, 1.0, 0.0, 1.0], 77, 400);
        assert!(b.lower >= 0.0 && b.upper <= 1.0 && b.lower <= b.upper);
    }

    #[test]
    fn irt_ranks_stronger_subject_higher_than_weaker() {
        let mk = |tid: &str, sid: &str, pass: bool| GradingVerdict {
            verdict_id: format!("{tid}-{sid}"),
            execution_id: "e".into(),
            campaign_id: "c".into(),
            task_id: tid.into(),
            domain: TaskDomain::CodeCreation,
            subject_id: sid.into(),
            model_version: "1".into(),
            seed: 1,
            grader_revision: "v1".into(),
            task_bundle_hash: "h".into(),
            status: if pass {
                VerdictStatus::Pass
            } else {
                VerdictStatus::Fail
            },
            error_category: ErrorCategory::None,
            refusal_class: RefusalClass::None,
            false_completion_detected: false,
            track_scores: TrackScores {
                correctness_passed: pass,
                partial_credit: if pass { 1.0 } else { 0.0 },
                edit_quality_score: 0.9,
                diff_churn_lines: 2,
                total_tokens: 100,
                cost_usd: Some(0.01),
                wall_time_ms: 10,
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
        };
        let verdicts = vec![
            mk("t1", "strong", true),
            mk("t2", "strong", true),
            mk("t3", "strong", true),
            mk("t1", "weak", true),
            mk("t2", "weak", false),
            mk("t3", "weak", false),
        ];
        let rep = fit_irt_diagnostics(&verdicts);
        assert_eq!(rep.subjects[0].subject_id, "strong");
        assert!(rep.subjects[0].theta > rep.subjects[1].theta);
        let cal = compute_calibration_report(&verdicts);
        assert_eq!(cal.len(), 2);
    }
}
