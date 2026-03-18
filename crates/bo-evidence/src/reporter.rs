use std::fs;
use std::path::Path;

use bo_domain::{BoError, BoResult, CampaignSummary, GradingVerdict};
use bo_stats::{
    IrtDiagnosticReport, ParetoReport, SubjectCalibrationSummary, analyze_pareto_frontier,
    compute_calibration_report, fit_irt_diagnostics,
};
use serde::{Deserialize, Serialize};

use crate::campaign::read_jsonl;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiagnosticsBundle {
    pub campaign_id: String,
    pub irt: IrtDiagnosticReport,
    pub pareto: ParetoReport,
    pub calibration: Vec<SubjectCalibrationSummary>,
}

/// Computes combined IRT, Pareto cost-latency frontier, and calibration diagnostics
/// for an existing campaign bundle directory.
pub fn build_diagnostics_bundle(bundle_dir: &Path) -> BoResult<DiagnosticsBundle> {
    let sum_raw =
        fs::read_to_string(bundle_dir.join("summary.json")).map_err(|source| BoError::Io {
            context: "read summary.json".to_string(),
            source,
        })?;
    let summary: CampaignSummary =
        serde_json::from_str(&sum_raw).map_err(|source| BoError::Serialization {
            context: "decode summary.json".to_string(),
            source,
        })?;
    let verdicts: Vec<GradingVerdict> = read_jsonl(&bundle_dir.join("verdicts.jsonl"))?;

    let irt = fit_irt_diagnostics(&verdicts);
    let pareto = analyze_pareto_frontier(&summary.subjects);
    let calibration = compute_calibration_report(&verdicts);

    Ok(DiagnosticsBundle {
        campaign_id: summary.campaign_id,
        irt,
        pareto,
        calibration,
    })
}

/// Exports verdict rows as RFC-4180 CSV with provenance metadata columns.
pub fn export_verdicts_csv(bundle_dir: &Path) -> BoResult<String> {
    let verdicts: Vec<GradingVerdict> = read_jsonl(&bundle_dir.join("verdicts.jsonl"))?;
    let mut csv = String::from(
        "verdict_id,task_id,domain,subject_id,model_version,seed,status,error_category,refusal_class,false_completion,partial_credit,edit_quality,total_tokens,cost_usd,wall_time_ms,mutation_score\n",
    );
    for v in verdicts {
        let cost = v
            .track_scores
            .cost_usd
            .map(|c| format!("{c:.6}"))
            .unwrap_or_else(|| "unknown".to_string());
        let mut_score = v
            .mutation_report
            .as_ref()
            .map(|m| format!("{:.4}", m.mutation_score))
            .unwrap_or_else(|| "n/a".to_string());
        csv.push_str(&format!(
            "{},{},{},{},{},{},{:?},{},{:?},{},{:.4},{:.4},{},{},{},{}\n",
            v.verdict_id,
            v.task_id,
            v.domain.as_str(),
            v.subject_id,
            v.model_version,
            v.seed,
            v.status,
            v.error_category.as_str(),
            v.refusal_class,
            v.false_completion_detected,
            v.track_scores.partial_credit,
            v.track_scores.edit_quality_score,
            v.track_scores.total_tokens,
            cost,
            v.track_scores.wall_time_ms,
            mut_score
        ));
    }
    Ok(csv)
}
