use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use bo_domain::{BoError, BoResult, CampaignSummary, TaskDomain};
use serde::{Deserialize, Serialize};

/// Compact cross-campaign performance row used in observatory portfolio comparisons.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CampaignTrendRow {
    pub campaign_dir: String,
    pub campaign_id: String,
    pub split: String,
    pub total_tasks: usize,
    pub total_executions: usize,
    pub best_subject: String,
    pub best_pass_rate: f64,
    pub baseline_pass_rate: f64,
    pub uplift_over_baseline: f64,
    pub total_false_completions: usize,
    pub domain_max_pass_rates: BTreeMap<TaskDomain, f64>,
}

/// Aggregated longitudinal summary across all campaign directories under `evidence/`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PortfolioMatrixReport {
    pub evidence_root: String,
    pub campaigns_scanned: usize,
    pub rows: Vec<CampaignTrendRow>,
}

/// Scans campaign directories under `evidence_root` and builds a cross-campaign summary matrix.
pub fn build_portfolio_matrix(evidence_root: &Path) -> BoResult<PortfolioMatrixReport> {
    if !evidence_root.exists() {
        return Ok(PortfolioMatrixReport {
            evidence_root: evidence_root.display().to_string(),
            campaigns_scanned: 0,
            rows: Vec::new(),
        });
    }

    let mut dirs = Vec::new();
    for entry in fs::read_dir(evidence_root).map_err(|source| BoError::Io {
        context: format!("read_dir {}", evidence_root.display()),
        source,
    })? {
        let entry = entry.map_err(|source| BoError::Io {
            context: "evidence entry".to_string(),
            source,
        })?;
        let p = entry.path();
        if p.is_dir() && p.join("summary.json").exists() {
            dirs.push(p);
        }
    }
    dirs.sort();

    let mut rows = Vec::new();
    for dir in dirs {
        let raw = fs::read_to_string(dir.join("summary.json")).map_err(|source| BoError::Io {
            context: format!("read {}/summary.json", dir.display()),
            source,
        })?;
        let summary: CampaignSummary =
            serde_json::from_str(&raw).map_err(|source| BoError::Serialization {
                context: format!("parse {}/summary.json", dir.display()),
                source,
            })?;

        let mut best_subject = String::new();
        let mut best_rate = -1.0f64;
        let mut baseline_rate = 0.0f64;
        let mut false_completions = 0usize;
        let mut domain_max: BTreeMap<TaskDomain, f64> = BTreeMap::new();

        for s in &summary.subjects {
            false_completions += s.false_completion_count;
            if s.subject_id.contains("baseline") {
                baseline_rate = s.hard_pass_rate;
            } else if s.hard_pass_rate > best_rate {
                best_rate = s.hard_pass_rate;
                best_subject = s.subject_id.clone();
            }
            for (dom, rate) in &s.domain_pass_rates {
                let entry = domain_max.entry(*dom).or_insert(0.0);
                if *rate > *entry {
                    *entry = *rate;
                }
            }
        }
        if best_rate < 0.0 {
            best_rate = baseline_rate;
        }

        let dir_name = dir
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("campaign")
            .to_string();

        rows.push(CampaignTrendRow {
            campaign_dir: dir_name,
            campaign_id: summary.campaign_id,
            split: summary.split,
            total_tasks: summary.total_tasks,
            total_executions: summary.total_executions,
            best_subject,
            best_pass_rate: best_rate,
            baseline_pass_rate: baseline_rate,
            uplift_over_baseline: best_rate - baseline_rate,
            total_false_completions: false_completions,
            domain_max_pass_rates: domain_max,
        });
    }

    Ok(PortfolioMatrixReport {
        evidence_root: evidence_root.display().to_string(),
        campaigns_scanned: rows.len(),
        rows,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn empty_evidence_dir_returns_zero_campaigns() {
        let tmp = TempDir::new().unwrap();
        let rep = build_portfolio_matrix(tmp.path()).unwrap();
        assert_eq!(rep.campaigns_scanned, 0);
        assert!(rep.rows.is_empty());
    }
}
