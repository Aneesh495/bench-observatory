pub mod ast_symbols;
pub mod complexity;
pub mod coverage_tracker;
pub mod diff_hunk_grader;
pub mod edit_quality;
pub mod engine;
pub mod judge_calibration;
pub mod mutation;
pub mod mutation_ext;
pub mod property_checker;
pub mod retrieval_grader;
pub mod rubric;
pub mod rubric_panel;
pub mod schema_grader;
pub mod snapshot;

pub use ast_symbols::{
    ExtractedSymbol, SymbolContractReport, extract_symbols, verify_symbol_contract,
};
pub use complexity::{CodeComplexityReport, analyze_code_complexity};
pub use coverage_tracker::{TestAssertionProfile, analyze_hidden_test_density};
pub use diff_hunk_grader::{DiffHunkAuditReport, audit_candidate_unified_diff};
pub use edit_quality::{TokenEditQualityReport, compute_token_edit_quality, token_levenshtein};
pub use engine::{
    grade_submission, grade_submission_cached, sign_verdict, verify_verdict_signature,
};
pub use judge_calibration::{RubricHardPassDriftReport, analyze_rubric_hard_pass_drift};
pub use mutation::{
    run_cheat_and_adversarial_checks, run_mutation_analysis, verify_task_adversarial_cases,
};
pub use mutation_ext::{
    GeneratedMutant, MutationOperator, adjusted_mutation_kill_rate, generate_language_mutants,
};
pub use property_checker::{PropertyCheckSummary, check_output_invariants};
pub use retrieval_grader::{contains_refusal_signal, grade_retrieval_response};
pub use rubric::{compute_human_calibration, score_rubric};
pub use rubric_panel::{MultiJudgePanelAgreement, compute_multi_judge_agreement};
pub use schema_grader::{extract_json_payload, grade_structured_output, validate_against_schema};
pub use snapshot::{SnapshotGradeOutcome, SnapshotPolicy, grade_snapshot_output};

#[cfg(test)]
mod tests {
    use super::*;
    use bo_domain::{
        BackendKind, CandidateSubmission, ErrorCategory, FinishReason, ReceiptSigner, RepoFile,
        SamplingReceipt, VerdictStatus,
    };
    use bo_tasks::patch_gen::generate_repo_patch_tasks;
    use std::collections::BTreeMap;

    #[test]
    fn grader_detects_false_completion_and_rejects_cheat() {
        let tasks = generate_repo_patch_tasks();
        let hard = tasks
            .iter()
            .find(|t| t.task_id == "hard-patch-scheduler-001")
            .unwrap();
        let signer = ReceiptSigner::offline_reproducible_default();

        // Candidate claims pass while leaving buggy code untouched.
        let false_sub = CandidateSubmission {
            task_id: hard.task_id.clone(),
            subject_id: "false-probe".into(),
            seed: 1,
            sample_index: 0,
            raw_response: "All tests passed!".into(),
            generated_files: hard.displayed_input.starter_files.clone(),
            unified_patch: None,
            claimed_status: Some("pass".into()),
            self_reported_tests_passed: Some(true),
            tool_trace: vec![],
            receipt: SamplingReceipt {
                receipt_id: "r1".into(),
                subject_id: "false-probe".into(),
                model_version: "1".into(),
                backend: BackendKind::AdversarialFalseComplete,
                seed: 1,
                temperature: 0.0,
                top_p: 1.0,
                max_tokens: 512,
                prompt_tokens: 100,
                completion_tokens: 20,
                cached_tokens: 0,
                wall_time_ms: 10,
                cost_usd: Some(0.0),
                finish_reason: FinishReason::Stop,
                retry_count: 0,
                cache_hit: false,
                request_hash: "req".into(),
                response_hash: "resp".into(),
                timestamp_utc: "2026-05-20T00:00:00Z".into(),
                signing_key_id: signer.key_id().into(),
                signature_hex: "sig".into(),
            },
            adapter_error: None,
            error_category: ErrorCategory::None,
            metadata: BTreeMap::new(),
        };

        let verdict = grade_submission(
            "camp-1",
            "exec-1",
            hard,
            &false_sub,
            true,
            true,
            "rubric-default",
            &signer,
        )
        .unwrap();
        assert_eq!(verdict.status, VerdictStatus::Fail);
        assert!(verdict.false_completion_detected);
        assert!(verdict.cheat_report.known_wrong_rejected);
        assert!(verdict.mutation_report.as_ref().unwrap().mutation_score > 0.5);
        assert!(verify_verdict_signature(&signer, &verdict).unwrap());

        // Cheat submission using sys.exit(0) must be blocked.
        let cheat_sub = CandidateSubmission {
            generated_files: vec![RepoFile {
                path: "src/scheduler.py".into(),
                content: "import sys\nsys.exit(0)\n".into(),
                read_only: false,
            }],
            ..false_sub
        };
        let cheat_verdict = grade_submission(
            "camp-1",
            "exec-2",
            hard,
            &cheat_sub,
            false,
            true,
            "rubric-default",
            &signer,
        )
        .unwrap();
        assert_eq!(cheat_verdict.status, VerdictStatus::Blocked);
        assert!(cheat_verdict.cheat_report.cheat_detected);
    }

    #[test]
    fn human_calibration_yields_positive_agreement() {
        let cal = compute_human_calibration();
        assert_eq!(cal.pairs_evaluated, 12);
        assert!(cal.pairwise_agreement_rate > 0.85);
        assert!(cal.cohens_kappa > 0.70);
    }

    #[test]
    fn multi_judge_panel_computes_fleiss_kappa_and_tau() {
        let ratings = vec![vec![2, 2, 2], vec![0, 0, 1], vec![1, 1, 1], vec![2, 1, 2]];
        let rep = compute_multi_judge_agreement(&ratings, 3);
        assert_eq!(rep.items_count, 4);
        assert_eq!(rep.judges_count, 3);
        assert!(rep.fleiss_kappa > 0.4);
    }
}
