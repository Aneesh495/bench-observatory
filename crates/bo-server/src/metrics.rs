use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::fs;
use std::path::Path;

use bo_domain::{BoError, BoResult, CampaignSummary, GradingVerdict, VerdictStatus};
use bo_evidence::read_jsonl;
use serde::Serialize;

/// Compact matrix payload of `(task_id x subject_id)` pass fractions for heatmap rendering.
#[derive(Debug, Clone, Serialize)]
pub struct TaskSubjectMatrix {
    pub campaign_id: String,
    pub subjects: Vec<String>,
    pub rows: Vec<TaskMatrixRow>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TaskMatrixRow {
    pub task_id: String,
    pub domain: String,
    pub pass_fractions: Vec<Option<f64>>,
}

pub fn build_task_subject_matrix(bundle_dir: &Path) -> BoResult<TaskSubjectMatrix> {
    let summary: CampaignSummary = serde_json::from_str(
        &fs::read_to_string(bundle_dir.join("summary.json")).map_err(|source| BoError::Io {
            context: "read summary.json".to_string(),
            source,
        })?,
    )
    .map_err(|source| BoError::Serialization {
        context: "decode summary.json".to_string(),
        source,
    })?;
    let verdicts: Vec<GradingVerdict> = read_jsonl(&bundle_dir.join("verdicts.jsonl"))?;

    let subjects: Vec<String> = summary
        .subjects
        .iter()
        .map(|s| s.subject_id.clone())
        .collect();

    let mut task_domains: BTreeMap<String, String> = BTreeMap::new();
    let mut cell_acc: BTreeMap<(String, String), (usize, usize)> = BTreeMap::new();
    let mut task_ids: BTreeSet<String> = BTreeSet::new();

    for v in &verdicts {
        task_ids.insert(v.task_id.clone());
        task_domains
            .entry(v.task_id.clone())
            .or_insert_with(|| v.domain.as_str().to_string());
        let entry = cell_acc
            .entry((v.task_id.clone(), v.subject_id.clone()))
            .or_insert((0, 0));
        entry.1 += 1;
        if v.status == VerdictStatus::Pass {
            entry.0 += 1;
        }
    }

    let mut rows = Vec::with_capacity(task_ids.len());
    for tid in task_ids {
        let domain = task_domains.get(&tid).cloned().unwrap_or_default();
        let pass_fractions = subjects
            .iter()
            .map(|sid| {
                cell_acc
                    .get(&(tid.clone(), sid.clone()))
                    .map(|&(p, t)| if t == 0 { 0.0 } else { p as f64 / t as f64 })
            })
            .collect();
        rows.push(TaskMatrixRow {
            task_id: tid,
            domain,
            pass_fractions,
        });
    }

    Ok(TaskSubjectMatrix {
        campaign_id: summary.campaign_id,
        subjects,
        rows,
    })
}

/// Renders Prometheus-formatted telemetry counters for the loaded suite and latest campaigns.
pub fn render_prometheus_metrics(
    suite_id: &str,
    task_count: usize,
    sealed: bool,
    summaries: &[CampaignSummary],
) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "# HELP bo_suite_tasks_total Number of tasks in loaded Bench Observatory catalog"
    );
    let _ = writeln!(out, "# TYPE bo_suite_tasks_total gauge");
    let _ = writeln!(
        out,
        "bo_suite_tasks_total{{suite_id=\"{suite_id}\",sealed=\"{sealed}\"}} {task_count}"
    );
    let _ = writeln!(
        out,
        "# HELP bo_campaign_pass_rate Hard pass rate by campaign and subject"
    );
    let _ = writeln!(out, "# TYPE bo_campaign_pass_rate gauge");
    for sum in summaries {
        for sub in &sum.subjects {
            let _ = writeln!(
                out,
                "bo_campaign_pass_rate{{campaign_id=\"{}\",subject_id=\"{}\"}} {:.6}",
                sum.campaign_id, sub.subject_id, sub.hard_pass_rate
            );
            let _ = writeln!(
                out,
                "bo_campaign_false_completions_total{{campaign_id=\"{}\",subject_id=\"{}\"}} {}",
                sum.campaign_id, sub.subject_id, sub.false_completion_count
            );
        }
    }
    out
}
