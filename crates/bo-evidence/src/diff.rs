use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use bo_domain::{BoResult, GradingVerdict, TaskDomain, VerdictStatus};
use serde::{Deserialize, Serialize};

use crate::campaign::read_jsonl;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiffOutcome {
    Fixed,
    Regressed,
    PersistentPass,
    PersistentFail,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VerdictDiffEntry {
    pub task_id: String,
    pub domain: TaskDomain,
    pub subject_id: String,
    pub seed: u64,
    pub outcome: DiffOutcome,
    pub baseline_status: VerdictStatus,
    pub candidate_status: VerdictStatus,
    pub token_delta: i64,
    pub wall_ms_delta: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CampaignDiffReport {
    pub baseline_dir: String,
    pub candidate_dir: String,
    pub compared_executions: usize,
    pub fixed_count: usize,
    pub regressed_count: usize,
    pub persistent_pass_count: usize,
    pub persistent_fail_count: usize,
    pub flaky_task_ids: Vec<String>,
    pub mean_token_delta: f64,
    pub mean_wall_ms_delta: f64,
    pub entries: Vec<VerdictDiffEntry>,
}

/// Compares two campaign evidence bundles across paired `(task_id, subject_id, seed)` keys
/// to surface regressions, fixes, and cross-seed flakiness.
pub fn diff_campaigns(baseline_dir: &Path, candidate_dir: &Path) -> BoResult<CampaignDiffReport> {
    let base_verdicts: Vec<GradingVerdict> = read_jsonl(&baseline_dir.join("verdicts.jsonl"))?;
    let cand_verdicts: Vec<GradingVerdict> = read_jsonl(&candidate_dir.join("verdicts.jsonl"))?;

    let base_map: BTreeMap<(String, String, u64), GradingVerdict> = base_verdicts
        .into_iter()
        .map(|v| ((v.task_id.clone(), v.subject_id.clone(), v.seed), v))
        .collect();
    let cand_map: BTreeMap<(String, String, u64), GradingVerdict> = cand_verdicts
        .into_iter()
        .map(|v| ((v.task_id.clone(), v.subject_id.clone(), v.seed), v))
        .collect();

    let mut entries = Vec::new();
    let mut fixed_count = 0usize;
    let mut regressed_count = 0usize;
    let mut persistent_pass_count = 0usize;
    let mut persistent_fail_count = 0usize;
    let mut token_delta_sum = 0i64;
    let mut wall_delta_sum = 0i64;
    let mut task_seed_statuses: BTreeMap<(String, String), BTreeSet<bool>> = BTreeMap::new();

    for (key, bv) in &base_map {
        if let Some(cv) = cand_map.get(key) {
            let bp = bv.status == VerdictStatus::Pass;
            let cp = cv.status == VerdictStatus::Pass;
            let outcome = match (bp, cp) {
                (false, true) => {
                    fixed_count += 1;
                    DiffOutcome::Fixed
                }
                (true, false) => {
                    regressed_count += 1;
                    DiffOutcome::Regressed
                }
                (true, true) => {
                    persistent_pass_count += 1;
                    DiffOutcome::PersistentPass
                }
                (false, false) => {
                    persistent_fail_count += 1;
                    DiffOutcome::PersistentFail
                }
            };
            task_seed_statuses
                .entry((cv.task_id.clone(), cv.subject_id.clone()))
                .or_default()
                .insert(cp);

            let td = cv.track_scores.total_tokens as i64 - bv.track_scores.total_tokens as i64;
            let wd = cv.track_scores.wall_time_ms as i64 - bv.track_scores.wall_time_ms as i64;
            token_delta_sum += td;
            wall_delta_sum += wd;

            entries.push(VerdictDiffEntry {
                task_id: cv.task_id.clone(),
                domain: cv.domain,
                subject_id: cv.subject_id.clone(),
                seed: cv.seed,
                outcome,
                baseline_status: bv.status,
                candidate_status: cv.status,
                token_delta: td,
                wall_ms_delta: wd,
            });
        }
    }

    let mut flaky_set: BTreeSet<String> = BTreeSet::new();
    for ((tid, _sid), outcomes) in task_seed_statuses {
        if outcomes.len() > 1 {
            flaky_set.insert(tid);
        }
    }

    let n = entries.len().max(1) as f64;
    Ok(CampaignDiffReport {
        baseline_dir: baseline_dir.display().to_string(),
        candidate_dir: candidate_dir.display().to_string(),
        compared_executions: entries.len(),
        fixed_count,
        regressed_count,
        persistent_pass_count,
        persistent_fail_count,
        flaky_task_ids: flaky_set.into_iter().collect(),
        mean_token_delta: token_delta_sum as f64 / n,
        mean_wall_ms_delta: wall_delta_sum as f64 / n,
        entries,
    })
}
