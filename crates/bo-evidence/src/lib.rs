pub mod archive_bundle;
pub mod audit_store;
pub mod campaign;
pub mod demo;
pub mod diff;
pub mod gate_evaluator;
pub mod html_report;
pub mod html_report_ext;
pub mod leaderboard_diff;
pub mod neg_controls;
pub mod oracle_verify;
pub mod portfolio_matrix;
pub mod recovery;
pub mod regression_matrix;
pub mod reporter;
pub mod subject_profile;
pub mod verifier;

pub use archive_bundle::{
    BundleFileChecksum, BundleInventoryManifest, build_bundle_inventory, verify_bundle_sha256sums,
    write_bundle_sha256sums,
};
pub use audit_store::{append_bundle_audit_event, verify_bundle_audit_chain};
pub use campaign::{
    CampaignCheckpoint, default_acceptance_config, file_sha256, read_jsonl, rejudge_campaign,
    render_acceptance_markdown, replay_single_verdict, run_campaign, write_jsonl,
};
pub use demo::run_hard_patch_demonstration;
pub use diff::{CampaignDiffReport, DiffOutcome, VerdictDiffEntry, diff_campaigns};
pub use gate_evaluator::evaluate_acceptance_gates;
pub use html_report::{export_bundle_html_report, render_standalone_html_report};
pub use html_report_ext::render_gates_html_section;
pub use leaderboard_diff::{LeaderboardRankPair, SeparationTier, compute_leaderboard_separation};
pub use neg_controls::run_semantic_negative_controls;
pub use oracle_verify::{OracleSuiteReport, verify_oracle_suite};
pub use portfolio_matrix::{CampaignTrendRow, PortfolioMatrixReport, build_portfolio_matrix};
pub use recovery::{RecoveryReport, audit_and_recover_bundle};
pub use regression_matrix::{
    StabilityMatrixReport, SubjectStabilitySummary, TaskStabilityCell, TaskStabilityClass,
    build_stability_matrix,
};
pub use reporter::{DiagnosticsBundle, build_diagnostics_bundle, export_verdicts_csv};
pub use subject_profile::{
    LatencyQuantiles, RefusalMetrics, SubjectCapabilityProfile, build_subject_capability_profiles,
};
pub use verifier::verify_evidence_bundle;

#[cfg(test)]
mod tests {
    use super::*;
    use bo_domain::ReceiptSigner;
    use bo_tasks::bootstrap_observatory_suite;
    use tempfile::TempDir;

    #[test]
    fn hard_patch_demo_and_all_six_negative_controls_verify() {
        let signer = ReceiptSigner::offline_reproducible_default();
        let (catalog, _) = bootstrap_observatory_suite("observatory-v1", &signer).unwrap();
        let tmp = TempDir::new().unwrap();
        let demo_dir = tmp.path().join("demo");

        let demo = run_hard_patch_demonstration(&catalog, &demo_dir, "test-sha", &signer).unwrap();
        assert!(demo.verification.passed);
        assert_eq!(demo.verdicts.len(), 4);
        assert_eq!(demo.independent_rerun_verdicts.len(), 4);
        assert!(demo.verdicts.iter().any(|v| v.false_completion_detected));

        let neg = run_semantic_negative_controls(&demo_dir, &signer).unwrap();
        assert_eq!(neg.total_controls, 6);
        for c in &neg.cases {
            assert!(
                c.rejected_by_verifier,
                "negative control {} was NOT rejected!",
                c.control_id
            );
        }
        assert!(neg.all_rejected);
    }
}
