use std::collections::BTreeMap;

use bo_domain::{GradingVerdict, TaskDomain, VerdictStatus};
use serde::{Deserialize, Serialize};

/// Stability classification of a single `(subject_id, task_id)` cell across repeated seeds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskStabilityClass {
    AlwaysPass,
    AlwaysFail,
    SeedFlaky,
    FalseCompletionTrap,
}

/// Per `(subject_id, task_id)` stability summary across all evaluated seeds.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskStabilityCell {
    pub subject_id: String,
    pub task_id: String,
    pub domain: TaskDomain,
    pub stability: TaskStabilityClass,
    pub seeds_evaluated: usize,
    pub seeds_passed: usize,
    pub false_completion_seeds: usize,
}

/// Per-subject stability class counts aggregated over all tasks in a campaign.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubjectStabilitySummary {
    pub subject_id: String,
    pub total_tasks: usize,
    pub always_pass: usize,
    pub always_fail: usize,
    pub seed_flaky: usize,
    pub false_completion_trap: usize,
    pub flakiness_rate: f64,
}

/// Full campaign stability matrix combining per-subject aggregates and non-trivial cells.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StabilityMatrixReport {
    pub campaign_id: String,
    pub subject_summaries: Vec<SubjectStabilitySummary>,
    pub notable_cells: Vec<TaskStabilityCell>,
}

/// Classifies every `(subject_id, task_id)` group in `verdicts` across seeds into
/// `AlwaysPass`, `AlwaysFail`, `SeedFlaky`, or `FalseCompletionTrap`.
pub fn build_stability_matrix(
    campaign_id: &str,
    verdicts: &[GradingVerdict],
) -> StabilityMatrixReport {
    let mut grouped: BTreeMap<(&str, &str), Vec<&GradingVerdict>> = BTreeMap::new();
    for v in verdicts {
        grouped
            .entry((v.subject_id.as_str(), v.task_id.as_str()))
            .or_default()
            .push(v);
    }

    let mut by_subj: BTreeMap<String, SubjectStabilitySummary> = BTreeMap::new();
    let mut notable = Vec::new();

    for ((subj, task), rows) in grouped {
        let domain = rows[0].domain;
        let total_seeds = rows.len();
        let passed_seeds = rows
            .iter()
            .filter(|r| r.status == VerdictStatus::Pass)
            .count();
        let fc_seeds = rows.iter().filter(|r| r.false_completion_detected).count();

        let stability = if fc_seeds > 0 && passed_seeds == 0 {
            TaskStabilityClass::FalseCompletionTrap
        } else if passed_seeds == total_seeds {
            TaskStabilityClass::AlwaysPass
        } else if passed_seeds == 0 {
            TaskStabilityClass::AlwaysFail
        } else {
            TaskStabilityClass::SeedFlaky
        };

        let entry = by_subj
            .entry(subj.to_string())
            .or_insert_with(|| SubjectStabilitySummary {
                subject_id: subj.to_string(),
                total_tasks: 0,
                always_pass: 0,
                always_fail: 0,
                seed_flaky: 0,
                false_completion_trap: 0,
                flakiness_rate: 0.0,
            });
        entry.total_tasks += 1;
        match stability {
            TaskStabilityClass::AlwaysPass => entry.always_pass += 1,
            TaskStabilityClass::AlwaysFail => entry.always_fail += 1,
            TaskStabilityClass::SeedFlaky => entry.seed_flaky += 1,
            TaskStabilityClass::FalseCompletionTrap => entry.false_completion_trap += 1,
        }

        if stability == TaskStabilityClass::SeedFlaky
            || stability == TaskStabilityClass::FalseCompletionTrap
        {
            notable.push(TaskStabilityCell {
                subject_id: subj.to_string(),
                task_id: task.to_string(),
                domain,
                stability,
                seeds_evaluated: total_seeds,
                seeds_passed: passed_seeds,
                false_completion_seeds: fc_seeds,
            });
        }
    }

    let mut summaries: Vec<SubjectStabilitySummary> = by_subj
        .into_values()
        .map(|mut s| {
            s.flakiness_rate = if s.total_tasks == 0 {
                0.0
            } else {
                s.seed_flaky as f64 / s.total_tasks as f64
            };
            s
        })
        .collect();
    summaries.sort_by(|a, b| a.subject_id.cmp(&b.subject_id));
    notable.sort_by(|a, b| {
        a.subject_id
            .cmp(&b.subject_id)
            .then_with(|| a.task_id.cmp(&b.task_id))
    });

    StabilityMatrixReport {
        campaign_id: campaign_id.to_string(),
        subject_summaries: summaries,
        notable_cells: notable,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bo_domain::{CheatDetectionReport, ErrorCategory, RefusalClass, TrackScores};

    fn v(subj: &str, task: &str, seed: u64, pass: bool, fc: bool) -> GradingVerdict {
        GradingVerdict {
            verdict_id: format!("{subj}-{task}-{seed}"),
            execution_id: "e".into(),
            campaign_id: "c1".into(),
            task_id: task.into(),
            domain: TaskDomain::RepoPatch,
            subject_id: subj.into(),
            model_version: "v1".into(),
            seed,
            grader_revision: "g1".into(),
            task_bundle_hash: "h".into(),
            status: if pass {
                VerdictStatus::Pass
            } else {
                VerdictStatus::Fail
            },
            error_category: ErrorCategory::None,
            refusal_class: RefusalClass::None,
            false_completion_detected: fc,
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
    fn classifies_stable_flaky_and_false_completion_cells() {
        let rows = vec![
            v("beam", "t1", 1, true, false),
            v("beam", "t1", 2, true, false),
            v("fast", "t1", 1, true, false),
            v("fast", "t1", 2, false, false),
            v("adv", "t1", 1, false, true),
        ];
        let rep = build_stability_matrix("c1", &rows);
        assert_eq!(rep.subject_summaries.len(), 3);
        let fast = rep
            .subject_summaries
            .iter()
            .find(|s| s.subject_id == "fast")
            .unwrap();
        assert_eq!(fast.seed_flaky, 1);
        assert_eq!(rep.notable_cells.len(), 2);
    }
}
