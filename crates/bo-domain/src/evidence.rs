use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::error::ErrorCategory;
use crate::grading::{GradingVerdict, HumanReviewCalibration};
use crate::task::TaskDomain;

/// Finding emitted by the contamination, duplicate, and held-out leakage detector.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LeakageFinding {
    pub finding_id: String,
    pub severity: String,
    pub rule: String,
    pub task_id: String,
    pub other_id: String,
    pub jaccard_similarity: f64,
    pub detail: String,
}

/// Summary of leakage and contamination checks over a task suite or campaign.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LeakageReport {
    pub suite_id: String,
    pub checked_utc: String,
    pub tasks_scanned: usize,
    pub corpus_entries_scanned: usize,
    pub contamination_cutoff_utc: String,
    pub passed: bool,
    pub exact_duplicates: usize,
    pub near_duplicates: usize,
    pub held_out_leaks: usize,
    pub cutoff_violations: usize,
    pub findings: Vec<LeakageFinding>,
}

/// Confidence interval bounds for rates or metric deltas.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConfidenceInterval {
    pub lower: f64,
    pub upper: f64,
    pub confidence_level: f64,
    pub method: String,
}

/// Unbiased pass@k estimate with confidence interval.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PassAtKEstimate {
    pub k: usize,
    pub estimate: f64,
    pub ci: ConfidenceInterval,
}

/// Aggregate evaluation statistics for one model subject across a campaign.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SubjectSummary {
    pub subject_id: String,
    pub model_version: String,
    pub total_executions: usize,
    pub unique_tasks: usize,
    pub passed_executions: usize,
    pub hard_pass_rate: f64,
    pub pass_at_k: Vec<PassAtKEstimate>,
    pub mean_partial_credit: f64,
    pub mean_edit_quality: f64,
    pub mean_rubric_score: Option<f64>,
    pub inter_seed_variance: f64,
    pub total_prompt_tokens: u64,
    pub total_completion_tokens: u64,
    pub total_cost_usd: Option<f64>,
    pub mean_wall_time_ms: f64,
    pub p95_wall_time_ms: u64,
    pub refusal_counts: BTreeMap<String, usize>,
    pub error_counts: BTreeMap<String, usize>,
    pub false_completion_count: usize,
    pub domain_pass_rates: BTreeMap<TaskDomain, f64>,
}

/// Paired statistical comparison between two model subjects over identical tasks and seeds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PairedComparison {
    pub subject_a: String,
    pub subject_b: String,
    pub paired_task_count: usize,
    pub a_only_wins: usize,
    pub b_only_wins: usize,
    pub both_pass: usize,
    pub both_fail: usize,
    pub rate_delta_a_minus_b: f64,
    pub bootstrap_delta_ci: ConfidenceInterval,
    pub mcnemar_chi2: f64,
    pub mcnemar_p_value: f64,
    pub preference_ordering_differs: bool,
}

/// Outcome of a single semantic negative control test against the independent verifier.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NegativeControlCaseResult {
    pub control_id: String,
    pub description: String,
    pub mutation_applied: String,
    pub ordinary_hashes_recomputed: bool,
    pub rejected_by_verifier: bool,
    pub detected_checks: Vec<String>,
}

/// Aggregated result across all semantic negative controls.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NegativeControlReport {
    pub suite_id: String,
    pub campaign_id: String,
    pub total_controls: usize,
    pub rejected_count: usize,
    pub all_rejected: bool,
    pub cases: Vec<NegativeControlCaseResult>,
}

/// Aggregate statistical and provenance summary for an entire campaign.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CampaignSummary {
    pub schema_version: String,
    pub campaign_id: String,
    pub suite_id: String,
    pub split: String,
    pub generated_utc: String,
    pub total_tasks: usize,
    pub total_executions: usize,
    pub subjects: Vec<SubjectSummary>,
    pub paired_comparisons: Vec<PairedComparison>,
    pub mean_mutation_score: f64,
    pub human_calibration: Option<HumanReviewCalibration>,
    pub leakage_passed: bool,
}

/// Reproducibility manifest pinning source, suite, toolchain, and artifact hashes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReproducibilityManifest {
    pub schema_version: String,
    pub campaign_id: String,
    pub suite_id: String,
    pub suite_merkle_root: String,
    pub campaign_config_hash: String,
    pub executions_sha256: String,
    pub verdicts_sha256: String,
    pub summary_sha256: String,
    pub leakage_report_sha256: String,
    pub source_revision: String,
    pub rust_toolchain: String,
    pub grader_revisions: Vec<String>,
    pub offline_reproducible: bool,
    pub signing_key_id: String,
    pub signature_hex: String,
}

/// Individual check row inside an independent verification report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerificationCheck {
    pub check_name: String,
    pub passed: bool,
    pub detail: String,
    pub error_category: ErrorCategory,
}

/// Final independent evidence verification output.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerificationReport {
    pub schema_version: String,
    pub campaign_id: String,
    pub bundle_dir: String,
    pub verified_utc: String,
    pub passed: bool,
    pub checks_run: usize,
    pub checks_failed: usize,
    pub checks: Vec<VerificationCheck>,
}

/// Portfolio demonstration record comparing two model variants, a deterministic baseline,
/// and a graded false completion on the same hard repository patch task.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HardPatchDemoResult {
    pub campaign_id: String,
    pub task_id: String,
    pub task_title: String,
    pub suite_merkle_root: String,
    pub verdicts: Vec<GradingVerdict>,
    pub independent_rerun_verdicts: Vec<GradingVerdict>,
    pub verification: VerificationReport,
}
