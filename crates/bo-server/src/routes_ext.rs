use axum::Json;
use axum::extract::{Path as AxumPath, State};
use bo_domain::{
    AcceptanceGateReport, AuditChainEntry, BoError, CampaignSummary, ExecutionRecord,
    GradingVerdict,
};
use bo_evidence::{
    PortfolioMatrixReport, RecoveryReport, StabilityMatrixReport, SubjectCapabilityProfile,
    audit_and_recover_bundle, build_portfolio_matrix, build_stability_matrix,
    build_subject_capability_profiles, evaluate_acceptance_gates, read_jsonl,
};
use bo_leakage::{SubjectSimilarityPair, cross_subject_solution_similarity};
use bo_sandbox::{OciBundleExport, export_task_oci_bundle};
use bo_stats::{
    AdjustedPairedTest, VarianceDecompositionReport, analyze_paired_power_and_fdr,
    compute_subject_variance_decomposition,
};
use serde::Serialize;

use crate::api::{ApiError, ObservatoryState, resolve_bundle_dir_pub};

#[derive(Serialize)]
pub struct AuditChainResponse {
    pub campaign_id: String,
    pub entry_count: usize,
    pub chain_valid: bool,
    pub entries: Vec<AuditChainEntry>,
}

pub async fn get_power_fdr_handler(
    State(state): State<ObservatoryState>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<Vec<AdjustedPairedTest>>, ApiError> {
    let dir = resolve_bundle_dir_pub(&state.evidence_root, &id)?;
    let raw = std::fs::read_to_string(dir.join("summary.json")).map_err(|source| BoError::Io {
        context: "read summary.json".to_string(),
        source,
    })?;
    let summary: CampaignSummary =
        serde_json::from_str(&raw).map_err(|source| BoError::Serialization {
            context: "decode summary.json".to_string(),
            source,
        })?;
    Ok(Json(analyze_paired_power_and_fdr(
        &summary.paired_comparisons,
    )))
}

pub async fn get_audit_chain_handler(
    State(state): State<ObservatoryState>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<AuditChainResponse>, ApiError> {
    let dir = resolve_bundle_dir_pub(&state.evidence_root, &id)?;
    let entries: Vec<AuditChainEntry> = read_jsonl(&dir.join("audit_chain.jsonl"))?;
    let valid = bo_evidence::verify_bundle_audit_chain(&dir, &state.signer).is_ok();
    Ok(Json(AuditChainResponse {
        campaign_id: id,
        entry_count: entries.len(),
        chain_valid: valid,
        entries,
    }))
}

pub async fn get_similarity_handler(
    State(state): State<ObservatoryState>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<Vec<SubjectSimilarityPair>>, ApiError> {
    let dir = resolve_bundle_dir_pub(&state.evidence_root, &id)?;
    let execs: Vec<ExecutionRecord> = read_jsonl(&dir.join("executions.jsonl"))?;
    let pairs = tokio::task::spawn_blocking(move || cross_subject_solution_similarity(&execs))
        .await
        .map_err(|e| BoError::Validation {
            field: "join".to_string(),
            message: e.to_string(),
        })?;
    Ok(Json(pairs))
}

pub async fn get_task_oci_export_handler(
    State(state): State<ObservatoryState>,
    AxumPath(task_id): AxumPath<String>,
) -> Result<Json<OciBundleExport>, ApiError> {
    let task = {
        let cat = state.catalog.read().unwrap();
        cat.tasks
            .iter()
            .find(|t| t.task_id == task_id)
            .cloned()
            .ok_or_else(|| BoError::NotFound {
                kind: "task".to_string(),
                id: task_id.clone(),
            })?
    };
    let export = tokio::task::spawn_blocking(move || {
        let tmp = tempfile::TempDir::new().map_err(|source| BoError::Io {
            context: "oci export tempdir".to_string(),
            source,
        })?;
        export_task_oci_bundle(&task, tmp.path())
    })
    .await
    .map_err(|e| BoError::Validation {
        field: "join".to_string(),
        message: e.to_string(),
    })??;
    Ok(Json(export))
}

pub async fn get_gates_handler(
    State(state): State<ObservatoryState>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<AcceptanceGateReport>, ApiError> {
    let dir = resolve_bundle_dir_pub(&state.evidence_root, &id)?;
    let rep = tokio::task::spawn_blocking(move || evaluate_acceptance_gates(&dir))
        .await
        .map_err(|e| BoError::Validation {
            field: "join".to_string(),
            message: e.to_string(),
        })??;
    Ok(Json(rep))
}

pub async fn get_portfolio_matrix_handler(
    State(state): State<ObservatoryState>,
) -> Result<Json<PortfolioMatrixReport>, ApiError> {
    let root = state.evidence_root.clone();
    let rep = tokio::task::spawn_blocking(move || build_portfolio_matrix(&root))
        .await
        .map_err(|e| BoError::Validation {
            field: "join".to_string(),
            message: e.to_string(),
        })??;
    Ok(Json(rep))
}

pub async fn recover_bundle_handler(
    State(state): State<ObservatoryState>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<RecoveryReport>, ApiError> {
    let dir = resolve_bundle_dir_pub(&state.evidence_root, &id)?;
    let rep = tokio::task::spawn_blocking(move || audit_and_recover_bundle(&dir, true))
        .await
        .map_err(|e| BoError::Validation {
            field: "join".to_string(),
            message: e.to_string(),
        })??;
    Ok(Json(rep))
}

pub async fn get_stability_matrix_handler(
    State(state): State<ObservatoryState>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<StabilityMatrixReport>, ApiError> {
    let dir = resolve_bundle_dir_pub(&state.evidence_root, &id)?;
    let verdicts: Vec<GradingVerdict> = read_jsonl(&dir.join("verdicts.jsonl"))?;
    let rep = tokio::task::spawn_blocking(move || build_stability_matrix(&id, &verdicts))
        .await
        .map_err(|e| BoError::Validation {
            field: "join".to_string(),
            message: e.to_string(),
        })?;
    Ok(Json(rep))
}

pub async fn get_variance_anova_handler(
    State(state): State<ObservatoryState>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<Vec<VarianceDecompositionReport>>, ApiError> {
    let dir = resolve_bundle_dir_pub(&state.evidence_root, &id)?;
    let verdicts: Vec<GradingVerdict> = read_jsonl(&dir.join("verdicts.jsonl"))?;
    let rep =
        tokio::task::spawn_blocking(move || compute_subject_variance_decomposition(&verdicts))
            .await
            .map_err(|e| BoError::Validation {
                field: "join".to_string(),
                message: e.to_string(),
            })?;
    Ok(Json(rep))
}

pub async fn get_subject_profiles_handler(
    State(state): State<ObservatoryState>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<Vec<SubjectCapabilityProfile>>, ApiError> {
    let dir = resolve_bundle_dir_pub(&state.evidence_root, &id)?;
    let verdicts: Vec<GradingVerdict> = read_jsonl(&dir.join("verdicts.jsonl"))?;
    let rep = tokio::task::spawn_blocking(move || build_subject_capability_profiles(&verdicts))
        .await
        .map_err(|e| BoError::Validation {
            field: "join".to_string(),
            message: e.to_string(),
        })?;
    Ok(Json(rep))
}
