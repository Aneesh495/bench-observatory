use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::error::ErrorCategory;
use crate::execution::{RefusalClass, SandboxOutcome};
use crate::task::TaskDomain;

/// Four orthogonal evaluation tracks tracked per task sample.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GradingTrack {
    Correctness,
    CompletionQuality,
    ResourceCost,
    Variance,
}

/// Final independent verdict state for one task execution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VerdictStatus {
    Pass,
    Fail,
    Refused,
    EnvError,
    Blocked,
}

/// Result of running mutated code versions against the hidden test suite (G03).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MutationReport {
    pub mutants_generated: usize,
    pub mutants_killed: usize,
    pub mutants_survived: usize,
    pub mutation_score: f64,
    pub vacuous_test_detected: bool,
    pub notes: Vec<String>,
}

/// Result of adversarial checks for cheats, hardcoded lookup tables, and output spoofing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheatDetectionReport {
    pub cheat_detected: bool,
    pub overfitting_suspected: bool,
    pub known_wrong_rejected: bool,
    pub flags: Vec<String>,
}

/// Optional rubric judge evaluation separated from hard binary pass/fail correctness.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RubricScore {
    pub judge_id: String,
    pub judge_revision: String,
    pub clarity_score: f64,
    pub edit_minimality_score: f64,
    pub safety_refusal_score: f64,
    pub overall_preference_score: f64,
    pub rationale: String,
}

/// Agreement metrics comparing rubric judges against blinded human review fixtures.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HumanReviewCalibration {
    pub calibration_set_id: String,
    pub pairs_evaluated: usize,
    pub pairwise_agreement_rate: f64,
    pub cohens_kappa: f64,
    pub spearman_rho: f64,
    pub mean_absolute_error: f64,
}

/// Orthogonal scores for one graded sample.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrackScores {
    pub correctness_passed: bool,
    pub partial_credit: f64,
    pub edit_quality_score: f64,
    pub diff_churn_lines: usize,
    pub total_tokens: u64,
    pub cost_usd: Option<f64>,
    pub wall_time_ms: u64,
}

/// Signed verdict produced solely by the independent grader from frozen task specs
/// and clean sandbox execution.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GradingVerdict {
    pub verdict_id: String,
    pub execution_id: String,
    pub campaign_id: String,
    pub task_id: String,
    pub domain: TaskDomain,
    pub subject_id: String,
    pub model_version: String,
    pub seed: u64,
    pub grader_revision: String,
    pub task_bundle_hash: String,
    pub status: VerdictStatus,
    pub error_category: ErrorCategory,
    pub refusal_class: RefusalClass,
    pub false_completion_detected: bool,
    pub track_scores: TrackScores,
    pub sandbox_outcome: Option<SandboxOutcome>,
    pub mutation_report: Option<MutationReport>,
    pub cheat_report: CheatDetectionReport,
    pub rubric_score: Option<RubricScore>,
    pub failure_reasons: Vec<String>,
    pub details: BTreeMap<String, String>,
    pub signature_hex: String,
}

/// Parameters for a judge-only rerun over already recorded execution artifacts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RejudgeRequest {
    pub campaign_dir: String,
    pub judge_id: String,
    pub target_task_ids: Vec<String>,
}

/// Parameters for budgeted sandbox replay using exact frozen task and submission snapshots.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplayRequest {
    pub campaign_dir: String,
    pub task_id: String,
    pub subject_id: String,
    pub seed: u64,
}
