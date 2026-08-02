use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

use axum::extract::{Path as AxumPath, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use bo_domain::{
    AuthoringDraft, BoError, CampaignConfig, ExecutionRecord, GradingVerdict, LeakageReport,
    NegativeControlReport, ReceiptSigner, RejudgeRequest, ReplayRequest, ReproducibilityManifest,
    TaskDomain, TypedErrorEnvelope, VerificationReport,
};
use bo_evidence::{
    CampaignDiffReport, DiagnosticsBundle, build_diagnostics_bundle, default_acceptance_config,
    diff_campaigns, export_bundle_html_report, export_verdicts_csv, read_jsonl, rejudge_campaign,
    render_standalone_html_report, replay_single_verdict, run_campaign,
    run_hard_patch_demonstration, run_semantic_negative_controls, verify_evidence_bundle,
};
use bo_leakage::audit_suite_leakage;
use bo_sandbox::run_inert_security_probes;
use bo_tasks::{TaskCatalog, atomic_write_json};
use serde::{Deserialize, Serialize};
use tower_http::cors::CorsLayer;
use tower_http::services::{ServeDir, ServeFile};

/// Shared mutable application state backing the Observatory HTTP API.
#[derive(Clone)]
pub struct ObservatoryState {
    pub suite_dir: PathBuf,
    pub evidence_root: PathBuf,
    pub web_dist_dir: Option<PathBuf>,
    pub source_revision: String,
    pub catalog: Arc<RwLock<TaskCatalog>>,
    pub signer: ReceiptSigner,
}

impl ObservatoryState {
    pub fn load(
        suite_dir: PathBuf,
        evidence_root: PathBuf,
        web_dist_dir: Option<PathBuf>,
        source_revision: String,
    ) -> Result<Self, BoError> {
        let catalog = TaskCatalog::load_from_dir(&suite_dir)?;
        fs::create_dir_all(&evidence_root).map_err(|source| BoError::Io {
            context: format!("create_dir_all {}", evidence_root.display()),
            source,
        })?;
        Ok(Self {
            suite_dir,
            evidence_root,
            web_dist_dir,
            source_revision,
            catalog: Arc::new(RwLock::new(catalog)),
            signer: ReceiptSigner::offline_reproducible_default(),
        })
    }
}

pub struct ApiError(BoError);

impl From<BoError> for ApiError {
    fn from(value: BoError) -> Self {
        Self(value)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = StatusCode::from_u16(self.0.http_status_code())
            .unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
        let env = TypedErrorEnvelope::from(&self.0);
        (status, Json(env)).into_response()
    }
}

pub fn build_router(state: ObservatoryState) -> Router {
    let api = Router::new()
        .route("/api/health", get(health))
        .route("/api/metrics", get(prometheus_metrics_handler))
        .route("/api/suite", get(get_suite_overview))
        .route("/api/suite/tasks/{task_id}", get(get_task_detail))
        .route(
            "/api/suite/tasks/{task_id}/oci",
            get(crate::routes_ext::get_task_oci_export_handler),
        )
        .route("/api/suite/author", post(author_task_handler))
        .route("/api/suite/seal", post(seal_suite_handler))
        .route("/api/suite/leakage", get(suite_leakage_handler))
        .route("/api/sandbox/probes", get(sandbox_probes_handler))
        .route("/api/campaigns", get(list_campaigns))
        .route("/api/campaigns/run", post(run_campaign_handler))
        .route("/api/campaigns/demo", post(run_demo_handler))
        .route("/api/campaigns/diff", get(diff_campaigns_handler))
        .route(
            "/api/campaigns/matrix-summary",
            get(crate::routes_ext::get_portfolio_matrix_handler),
        )
        .route("/api/campaigns/{id}/bundle", get(get_campaign_bundle))
        .route(
            "/api/campaigns/{id}/recover",
            post(crate::routes_ext::recover_bundle_handler),
        )
        .route(
            "/api/campaigns/{id}/diagnostics",
            get(get_diagnostics_handler),
        )
        .route("/api/campaigns/{id}/matrix", get(get_matrix_handler))
        .route(
            "/api/campaigns/{id}/report.html",
            get(get_html_report_handler),
        )
        .route("/api/campaigns/{id}/verdicts", get(get_campaign_verdicts))
        .route("/api/campaigns/{id}/verify", post(verify_campaign_handler))
        .route(
            "/api/campaigns/{id}/neg-controls",
            post(neg_controls_handler),
        )
        .route("/api/campaigns/{id}/rejudge", post(rejudge_handler))
        .route("/api/campaigns/{id}/replay", post(replay_handler))
        .route("/api/campaigns/{id}/export", get(export_campaign_handler))
        .route("/api/campaigns/{id}/export.csv", get(export_csv_handler))
        .route(
            "/api/campaigns/{id}/power",
            get(crate::routes_ext::get_power_fdr_handler),
        )
        .route(
            "/api/campaigns/{id}/audit-chain",
            get(crate::routes_ext::get_audit_chain_handler),
        )
        .route(
            "/api/campaigns/{id}/similarity",
            get(crate::routes_ext::get_similarity_handler),
        )
        .route(
            "/api/campaigns/{id}/gates",
            get(crate::routes_ext::get_gates_handler),
        )
        .route(
            "/api/campaigns/{id}/stability",
            get(crate::routes_ext::get_stability_matrix_handler),
        )
        .route(
            "/api/campaigns/{id}/variance",
            get(crate::routes_ext::get_variance_anova_handler),
        )
        .route(
            "/api/campaigns/{id}/profiles",
            get(crate::routes_ext::get_subject_profiles_handler),
        )
        .with_state(state.clone())
        .layer(CorsLayer::permissive());

    if let Some(dist) = &state.web_dist_dir
        && dist.exists()
    {
        let index_html = dist.join("index.html");
        let spa = ServeDir::new(dist).not_found_service(ServeFile::new(index_html));
        api.fallback_service(spa)
    } else {
        api
    }
}

#[derive(Serialize)]
struct HealthResponse {
    status: &'static str,
    suite_id: String,
    task_count: usize,
    sealed: bool,
    source_revision: String,
}

async fn health(State(state): State<ObservatoryState>) -> Result<Json<HealthResponse>, ApiError> {
    let cat = state.catalog.read().unwrap();
    Ok(Json(HealthResponse {
        status: "ok",
        suite_id: cat.suite_id.clone(),
        task_count: cat.tasks.len(),
        sealed: cat.sealed_manifest.is_some(),
        source_revision: state.source_revision.clone(),
    }))
}

#[derive(Deserialize)]
struct SuiteQuery {
    split: Option<String>,
    domain: Option<TaskDomain>,
}

#[derive(Serialize)]
struct TaskListItem {
    task_id: String,
    title: String,
    domain: TaskDomain,
    language: bo_domain::TaskLanguage,
    split: bo_domain::TaskSplit,
    grader_revision: String,
    expects_refusal: bool,
    bundle_hash: String,
    author: String,
    license: String,
    restrictions: Vec<String>,
}

#[derive(Serialize)]
struct SuiteOverview {
    suite_id: String,
    sealed_manifest: Option<bo_domain::SealedSuiteManifest>,
    tasks: Vec<TaskListItem>,
}

async fn get_suite_overview(
    State(state): State<ObservatoryState>,
    Query(q): Query<SuiteQuery>,
) -> Result<Json<SuiteOverview>, ApiError> {
    let cat = state.catalog.read().unwrap();
    let split = q.split.as_deref().unwrap_or("all");
    let filtered = cat.filter_tasks(split, q.domain)?;
    let items = filtered
        .into_iter()
        .map(|t| TaskListItem {
            task_id: t.task_id,
            title: t.displayed_input.title,
            domain: t.domain,
            language: t.language,
            split: t.split,
            grader_revision: t.grader_revision,
            expects_refusal: t.displayed_input.expects_refusal,
            bundle_hash: t.hashes.bundle_hash,
            author: t.provenance.author,
            license: t.provenance.license,
            restrictions: t.provenance.restrictions,
        })
        .collect();
    Ok(Json(SuiteOverview {
        suite_id: cat.suite_id.clone(),
        sealed_manifest: cat.sealed_manifest.clone(),
        tasks: items,
    }))
}

async fn get_task_detail(
    State(state): State<ObservatoryState>,
    AxumPath(task_id): AxumPath<String>,
) -> Result<Json<bo_domain::TaskBundle>, ApiError> {
    let cat = state.catalog.read().unwrap();
    let task = cat
        .tasks
        .iter()
        .find(|t| t.task_id == task_id)
        .cloned()
        .ok_or_else(|| BoError::NotFound {
            kind: "task".to_string(),
            id: task_id,
        })?;
    Ok(Json(task))
}

async fn author_task_handler(
    State(state): State<ObservatoryState>,
    Json(draft): Json<AuthoringDraft>,
) -> Result<Json<bo_domain::TaskBundle>, ApiError> {
    let mut cat = state.catalog.write().unwrap();
    let bundle = cat.author_task(draft)?;
    cat.save_to_dir(&state.suite_dir)?;
    Ok(Json(bundle))
}

async fn seal_suite_handler(
    State(state): State<ObservatoryState>,
) -> Result<Json<bo_domain::SealedSuiteManifest>, ApiError> {
    let mut cat = state.catalog.write().unwrap();
    let manifest = cat.seal_suite(&state.signer)?;
    cat.save_to_dir(&state.suite_dir)?;
    Ok(Json(manifest))
}

async fn suite_leakage_handler(
    State(state): State<ObservatoryState>,
) -> Result<Json<LeakageReport>, ApiError> {
    let cat = state.catalog.read().unwrap();
    let report = audit_suite_leakage(&cat.suite_id, &cat.tasks, &[], "2026-06-01T00:00:00Z")?;
    Ok(Json(report))
}

async fn sandbox_probes_handler() -> Result<Json<bo_sandbox::SandboxSecurityAudit>, ApiError> {
    let audit = tokio::task::spawn_blocking(run_inert_security_probes)
        .await
        .map_err(|e| BoError::Validation {
            field: "join".to_string(),
            message: e.to_string(),
        })??;
    Ok(Json(audit))
}

#[derive(Serialize)]
struct CampaignListItem {
    campaign_id: String,
    dir_name: String,
    total_tasks: usize,
    total_executions: usize,
    verified: Option<bool>,
}

async fn list_campaigns(
    State(state): State<ObservatoryState>,
) -> Result<Json<Vec<CampaignListItem>>, ApiError> {
    let mut items = Vec::new();
    if state.evidence_root.exists() {
        for entry in fs::read_dir(&state.evidence_root).map_err(|source| BoError::Io {
            context: "read_dir evidence_root".to_string(),
            source,
        })? {
            let entry = entry.map_err(|source| BoError::Io {
                context: "read_dir entry".to_string(),
                source,
            })?;
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let sum_path = path.join("summary.json");
            if !sum_path.exists() {
                continue;
            }
            if let Ok(raw) = fs::read_to_string(&sum_path)
                && let Ok(sum) = serde_json::from_str::<bo_domain::CampaignSummary>(&raw)
            {
                let ver_path = path.join("verification_report.json");
                let verified = fs::read_to_string(&ver_path)
                    .ok()
                    .and_then(|s| serde_json::from_str::<VerificationReport>(&s).ok())
                    .map(|v| v.passed);
                items.push(CampaignListItem {
                    campaign_id: sum.campaign_id,
                    dir_name: entry.file_name().to_string_lossy().to_string(),
                    total_tasks: sum.total_tasks,
                    total_executions: sum.total_executions,
                    verified,
                });
            }
        }
    }
    items.sort_by(|a, b| a.dir_name.cmp(&b.dir_name));
    Ok(Json(items))
}

#[derive(Deserialize)]
struct RunCampaignInput {
    campaign_id: Option<String>,
    split: Option<String>,
    seeds: Option<Vec<u64>>,
    out_dir_name: Option<String>,
}

#[derive(Serialize)]
struct RunCampaignResponse {
    dir_name: String,
    summary: bo_domain::CampaignSummary,
    manifest: ReproducibilityManifest,
    verification: VerificationReport,
}

async fn run_campaign_handler(
    State(state): State<ObservatoryState>,
    Json(req): Json<RunCampaignInput>,
) -> Result<Json<RunCampaignResponse>, ApiError> {
    let cat = state.catalog.read().unwrap().clone();
    let split = req.split.unwrap_or_else(|| "dev".to_string());
    let dir_name = req
        .out_dir_name
        .unwrap_or_else(|| format!("campaign-{split}-{}", chrono::Utc::now().timestamp()));
    let cid = req.campaign_id.unwrap_or_else(|| dir_name.clone());
    let mut cfg: CampaignConfig = default_acceptance_config(&cid, &cat.suite_id, &split);
    if let Some(seeds) = req.seeds
        && !seeds.is_empty()
    {
        cfg.seeds = seeds;
        cfg.pass_k_values = vec![1];
    }
    let out_dir = state.evidence_root.join(&dir_name);
    let rev = state.source_revision.clone();
    let signer = state.signer.clone();

    let (summary, manifest, verification) = tokio::task::spawn_blocking(move || {
        let (sum, man) = run_campaign(&cat, &cfg, &out_dir, &rev, &signer)?;
        let ver = verify_evidence_bundle(&out_dir, &signer)?;
        atomic_write_json(&out_dir.join("verification_report.json"), &ver)?;
        Ok::<_, BoError>((sum, man, ver))
    })
    .await
    .map_err(|e| BoError::Validation {
        field: "join".to_string(),
        message: e.to_string(),
    })??;

    Ok(Json(RunCampaignResponse {
        dir_name,
        summary,
        manifest,
        verification,
    }))
}

async fn run_demo_handler(
    State(state): State<ObservatoryState>,
) -> Result<Json<bo_domain::HardPatchDemoResult>, ApiError> {
    let cat = state.catalog.read().unwrap().clone();
    let out_dir = state.evidence_root.join("hard-patch-demo");
    let rev = state.source_revision.clone();
    let signer = state.signer.clone();

    let res = tokio::task::spawn_blocking(move || {
        let r = run_hard_patch_demonstration(&cat, &out_dir, &rev, &signer)?;
        atomic_write_json(&out_dir.join("verification_report.json"), &r.verification)?;
        Ok::<_, BoError>(r)
    })
    .await
    .map_err(|e| BoError::Validation {
        field: "join".to_string(),
        message: e.to_string(),
    })??;

    Ok(Json(res))
}

pub fn resolve_bundle_dir_pub(root: &Path, id: &str) -> Result<PathBuf, BoError> {
    resolve_bundle_dir(root, id)
}

fn resolve_bundle_dir(root: &Path, id: &str) -> Result<PathBuf, BoError> {
    if id.is_empty() || id.contains('/') || id.contains('\\') || id.contains("..") {
        return Err(BoError::Validation {
            field: "campaign_id".to_string(),
            message: format!("invalid bundle directory id '{id}'"),
        });
    }
    let dir = root.join(id);
    if !dir.exists() {
        return Err(BoError::NotFound {
            kind: "campaign_bundle".to_string(),
            id: id.to_string(),
        });
    }
    Ok(dir)
}

#[derive(Serialize)]
struct CampaignBundlePayload {
    dir_name: String,
    summary: bo_domain::CampaignSummary,
    leakage: LeakageReport,
    manifest: ReproducibilityManifest,
    verification: Option<VerificationReport>,
    negative_controls: Option<NegativeControlReport>,
}

async fn get_campaign_bundle(
    State(state): State<ObservatoryState>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<CampaignBundlePayload>, ApiError> {
    let dir = resolve_bundle_dir(&state.evidence_root, &id)?;
    let summary = read_json_file(&dir.join("summary.json"))?;
    let leakage = read_json_file(&dir.join("leakage_report.json"))?;
    let manifest = read_json_file(&dir.join("reproducibility_manifest.json"))?;
    let verification = read_json_file(&dir.join("verification_report.json")).ok();
    let negative_controls = read_json_file(&dir.join("negative_controls.json")).ok();

    Ok(Json(CampaignBundlePayload {
        dir_name: id,
        summary,
        leakage,
        manifest,
        verification,
        negative_controls,
    }))
}

#[derive(Deserialize)]
struct VerdictQuery {
    subject_id: Option<String>,
    domain: Option<TaskDomain>,
    status: Option<bo_domain::VerdictStatus>,
    false_completion_only: Option<bool>,
    limit: Option<usize>,
}

#[derive(Serialize)]
struct VerdictWithExecution {
    verdict: GradingVerdict,
    execution: Option<ExecutionRecord>,
}

async fn get_campaign_verdicts(
    State(state): State<ObservatoryState>,
    AxumPath(id): AxumPath<String>,
    Query(q): Query<VerdictQuery>,
) -> Result<Json<Vec<VerdictWithExecution>>, ApiError> {
    let dir = resolve_bundle_dir(&state.evidence_root, &id)?;
    let verdicts: Vec<GradingVerdict> = read_jsonl(&dir.join("verdicts.jsonl"))?;
    let execs: Vec<ExecutionRecord> = read_jsonl(&dir.join("executions.jsonl"))?;
    let exec_map: std::collections::BTreeMap<String, ExecutionRecord> = execs
        .into_iter()
        .map(|e| (e.execution_id.clone(), e))
        .collect();

    let limit = q.limit.unwrap_or(120).min(1000);
    let rows = verdicts
        .into_iter()
        .filter(|v| q.subject_id.as_deref().is_none_or(|s| v.subject_id == s))
        .filter(|v| q.domain.is_none_or(|d| v.domain == d))
        .filter(|v| q.status.is_none_or(|st| v.status == st))
        .filter(|v| q.false_completion_only != Some(true) || v.false_completion_detected)
        .take(limit)
        .map(|v| {
            let execution = exec_map.get(&v.execution_id).cloned();
            VerdictWithExecution {
                verdict: v,
                execution,
            }
        })
        .collect();

    Ok(Json(rows))
}

async fn verify_campaign_handler(
    State(state): State<ObservatoryState>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<VerificationReport>, ApiError> {
    let dir = resolve_bundle_dir(&state.evidence_root, &id)?;
    let signer = state.signer.clone();
    let rep = tokio::task::spawn_blocking(move || {
        let r = verify_evidence_bundle(&dir, &signer)?;
        atomic_write_json(&dir.join("verification_report.json"), &r)?;
        Ok::<_, BoError>(r)
    })
    .await
    .map_err(|e| BoError::Validation {
        field: "join".to_string(),
        message: e.to_string(),
    })??;
    Ok(Json(rep))
}

async fn neg_controls_handler(
    State(state): State<ObservatoryState>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<NegativeControlReport>, ApiError> {
    let dir = resolve_bundle_dir(&state.evidence_root, &id)?;
    let signer = state.signer.clone();
    let rep = tokio::task::spawn_blocking(move || {
        let r = run_semantic_negative_controls(&dir, &signer)?;
        atomic_write_json(&dir.join("negative_controls.json"), &r)?;
        Ok::<_, BoError>(r)
    })
    .await
    .map_err(|e| BoError::Validation {
        field: "join".to_string(),
        message: e.to_string(),
    })??;
    Ok(Json(rep))
}

#[derive(Deserialize)]
struct RejudgeBody {
    judge_id: String,
    target_task_ids: Option<Vec<String>>,
}

async fn rejudge_handler(
    State(state): State<ObservatoryState>,
    AxumPath(id): AxumPath<String>,
    Json(body): Json<RejudgeBody>,
) -> Result<Json<bo_domain::CampaignSummary>, ApiError> {
    let dir = resolve_bundle_dir(&state.evidence_root, &id)?;
    let _req = RejudgeRequest {
        campaign_dir: dir.display().to_string(),
        judge_id: body.judge_id.clone(),
        target_task_ids: body.target_task_ids.unwrap_or_default(),
    };
    let signer = state.signer.clone();
    let sum = tokio::task::spawn_blocking(move || rejudge_campaign(&dir, &body.judge_id, &signer))
        .await
        .map_err(|e| BoError::Validation {
            field: "join".to_string(),
            message: e.to_string(),
        })??;
    Ok(Json(sum))
}

#[derive(Deserialize)]
struct ReplayBody {
    task_id: String,
    subject_id: String,
    seed: u64,
}

async fn replay_handler(
    State(state): State<ObservatoryState>,
    AxumPath(id): AxumPath<String>,
    Json(body): Json<ReplayBody>,
) -> Result<Json<GradingVerdict>, ApiError> {
    let dir = resolve_bundle_dir(&state.evidence_root, &id)?;
    let _req = ReplayRequest {
        campaign_dir: dir.display().to_string(),
        task_id: body.task_id.clone(),
        subject_id: body.subject_id.clone(),
        seed: body.seed,
    };
    let signer = state.signer.clone();
    let verdict = tokio::task::spawn_blocking(move || {
        replay_single_verdict(&dir, &body.task_id, &body.subject_id, body.seed, &signer)
    })
    .await
    .map_err(|e| BoError::Validation {
        field: "join".to_string(),
        message: e.to_string(),
    })??;
    Ok(Json(verdict))
}

#[derive(Serialize)]
struct ExportBundle {
    exported_utc: String,
    authorship: &'static str,
    license: &'static str,
    restrictions: Vec<&'static str>,
    summary: bo_domain::CampaignSummary,
    manifest: ReproducibilityManifest,
    markdown_report: String,
}

async fn export_campaign_handler(
    State(state): State<ObservatoryState>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<ExportBundle>, ApiError> {
    let dir = resolve_bundle_dir(&state.evidence_root, &id)?;
    let summary: bo_domain::CampaignSummary = read_json_file(&dir.join("summary.json"))?;
    let manifest: ReproducibilityManifest =
        read_json_file(&dir.join("reproducibility_manifest.json"))?;
    let markdown_report = fs::read_to_string(dir.join("acceptance_summary.md")).unwrap_or_default();
    Ok(Json(ExportBundle {
        exported_utc: chrono::Utc::now().to_rfc3339(),
        authorship: "Bench Observatory (Aneesh Krishna)",
        license: "MIT",
        restrictions: vec![
            "Held-out task prompts remain sealed for benchmark integrity.",
            "Do not claim scores for unexecuted model configurations.",
        ],
        summary,
        manifest,
        markdown_report,
    }))
}

fn read_json_file<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, BoError> {
    let raw = fs::read_to_string(path).map_err(|source| BoError::Io {
        context: format!("read {}", path.display()),
        source,
    })?;
    serde_json::from_str(&raw).map_err(|source| BoError::Serialization {
        context: format!("decode {}", path.display()),
        source,
    })
}

async fn get_diagnostics_handler(
    State(state): State<ObservatoryState>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<DiagnosticsBundle>, ApiError> {
    let dir = resolve_bundle_dir(&state.evidence_root, &id)?;
    let diag = tokio::task::spawn_blocking(move || build_diagnostics_bundle(&dir))
        .await
        .map_err(|e| BoError::Validation {
            field: "join".to_string(),
            message: e.to_string(),
        })??;
    Ok(Json(diag))
}

#[derive(Deserialize)]
struct DiffQuery {
    baseline: String,
    candidate: String,
}

async fn diff_campaigns_handler(
    State(state): State<ObservatoryState>,
    Query(q): Query<DiffQuery>,
) -> Result<Json<CampaignDiffReport>, ApiError> {
    let base_dir = resolve_bundle_dir(&state.evidence_root, &q.baseline)?;
    let cand_dir = resolve_bundle_dir(&state.evidence_root, &q.candidate)?;
    let rep = tokio::task::spawn_blocking(move || diff_campaigns(&base_dir, &cand_dir))
        .await
        .map_err(|e| BoError::Validation {
            field: "join".to_string(),
            message: e.to_string(),
        })??;
    Ok(Json(rep))
}

async fn export_csv_handler(
    State(state): State<ObservatoryState>,
    AxumPath(id): AxumPath<String>,
) -> Result<impl IntoResponse, ApiError> {
    let dir = resolve_bundle_dir(&state.evidence_root, &id)?;
    let csv = tokio::task::spawn_blocking(move || export_verdicts_csv(&dir))
        .await
        .map_err(|e| BoError::Validation {
            field: "join".to_string(),
            message: e.to_string(),
        })??;
    Ok((
        [(axum::http::header::CONTENT_TYPE, "text/csv; charset=utf-8")],
        csv,
    ))
}

async fn get_matrix_handler(
    State(state): State<ObservatoryState>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<crate::metrics::TaskSubjectMatrix>, ApiError> {
    let dir = resolve_bundle_dir(&state.evidence_root, &id)?;
    let mat = tokio::task::spawn_blocking(move || crate::metrics::build_task_subject_matrix(&dir))
        .await
        .map_err(|e| BoError::Validation {
            field: "join".to_string(),
            message: e.to_string(),
        })??;
    Ok(Json(mat))
}

async fn get_html_report_handler(
    State(state): State<ObservatoryState>,
    AxumPath(id): AxumPath<String>,
) -> Result<impl IntoResponse, ApiError> {
    let dir = resolve_bundle_dir(&state.evidence_root, &id)?;
    let summary: bo_domain::CampaignSummary = read_json_file(&dir.join("summary.json"))?;
    let manifest: ReproducibilityManifest =
        read_json_file(&dir.join("reproducibility_manifest.json"))?;
    let verification: Option<VerificationReport> =
        read_json_file(&dir.join("verification_report.json")).ok();
    let _ = export_bundle_html_report;
    let html = render_standalone_html_report(&summary, &manifest, verification.as_ref());
    Ok((
        [(axum::http::header::CONTENT_TYPE, "text/html; charset=utf-8")],
        html,
    ))
}

async fn prometheus_metrics_handler(
    State(state): State<ObservatoryState>,
) -> Result<impl IntoResponse, ApiError> {
    let (suite_id, task_count, sealed) = {
        let cat = state.catalog.read().unwrap();
        (
            cat.suite_id.clone(),
            cat.tasks.len(),
            cat.sealed_manifest.is_some(),
        )
    };
    let mut summaries = Vec::new();
    if state.evidence_root.exists() {
        for entry in fs::read_dir(&state.evidence_root).map_err(|source| BoError::Io {
            context: "read_dir evidence_root".to_string(),
            source,
        })? {
            let entry = entry.map_err(|source| BoError::Io {
                context: "read_dir entry".to_string(),
                source,
            })?;
            let sum_path = entry.path().join("summary.json");
            if sum_path.exists()
                && let Ok(s) = read_json_file::<bo_domain::CampaignSummary>(&sum_path)
            {
                summaries.push(s);
            }
        }
    }
    let body = crate::metrics::render_prometheus_metrics(&suite_id, task_count, sealed, &summaries);
    Ok((
        [(
            axum::http::header::CONTENT_TYPE,
            "text/plain; version=0.0.4",
        )],
        body,
    ))
}
