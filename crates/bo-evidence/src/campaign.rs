use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::sync::Mutex;

use bo_adapters::execute_subject_on_task;
use bo_domain::{
    BackendKind, BoError, BoResult, CampaignConfig, CampaignSummary, ConfigVersion,
    ExecutionRecord, GradingVerdict, ModelSubjectConfig, MutationReport, PricingSchedule,
    ReceiptSigner, ReproducibilityManifest, ResourcePolicy, StorageBudget, TaskBundle, TaskDomain,
    canonical_sha256, sha256_bytes,
};
use bo_grader::{
    compute_human_calibration, grade_submission, grade_submission_cached,
    mutation::run_mutation_analysis, rubric::score_rubric, sign_verdict,
    verify_task_adversarial_cases,
};
use bo_leakage::audit_suite_leakage;
use bo_stats::summarize_campaign;
use bo_tasks::{TaskCatalog, atomic_write_json};
use chrono::Utc;
use serde::{Deserialize, Serialize};

/// Checkpoint persisted atomically during long campaigns to support safe restart recovery.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CampaignCheckpoint {
    pub campaign_id: String,
    pub completed_keys: BTreeSet<String>,
    pub updated_utc: String,
}

/// Builds the default 4-subject offline-reproducible campaign configuration covering
/// G02 (at least 3 authorized model configurations across paired tasks and seeds).
pub fn default_acceptance_config(campaign_id: &str, suite_id: &str, split: &str) -> CampaignConfig {
    CampaignConfig {
        schema_version: ConfigVersion::V1,
        campaign_id: campaign_id.to_string(),
        suite_id: suite_id.to_string(),
        split: split.to_string(),
        seeds: vec![101, 202, 303],
        pass_k_values: vec![1, 2, 3],
        subjects: vec![
            ModelSubjectConfig {
                subject_id: "local-synth-beam".to_string(),
                display_name: "Local Synth Beam v1.2".to_string(),
                model_version: "1.2.0".to_string(),
                backend: BackendKind::LocalSynthBeam,
                endpoint_url: None,
                api_key_env: None,
                cli_command: None,
                temperature: 0.2,
                top_p: 0.95,
                max_tokens: 4096,
                max_tool_steps: 16,
                authorized: true,
                pricing: Some(PricingSchedule {
                    input_per_million_usd: 0.40,
                    output_per_million_usd: 1.20,
                    cached_input_per_million_usd: 0.10,
                }),
                extra_params: BTreeMap::new(),
            },
            ModelSubjectConfig {
                subject_id: "local-synth-fast".to_string(),
                display_name: "Local Synth Fast v1.0".to_string(),
                model_version: "1.0.0".to_string(),
                backend: BackendKind::LocalSynthFast,
                endpoint_url: None,
                api_key_env: None,
                cli_command: None,
                temperature: 0.4,
                top_p: 0.95,
                max_tokens: 2048,
                max_tool_steps: 8,
                authorized: true,
                pricing: Some(PricingSchedule {
                    input_per_million_usd: 0.15,
                    output_per_million_usd: 0.45,
                    cached_input_per_million_usd: 0.05,
                }),
                extra_params: BTreeMap::new(),
            },
            ModelSubjectConfig {
                subject_id: "local-retrieval-pro".to_string(),
                display_name: "Local Retrieval Pro v1.1".to_string(),
                model_version: "1.1.0".to_string(),
                backend: BackendKind::LocalRetrievalPro,
                endpoint_url: None,
                api_key_env: None,
                cli_command: None,
                temperature: 0.1,
                top_p: 0.90,
                max_tokens: 4096,
                max_tool_steps: 10,
                authorized: true,
                pricing: Some(PricingSchedule {
                    input_per_million_usd: 0.30,
                    output_per_million_usd: 0.90,
                    cached_input_per_million_usd: 0.08,
                }),
                extra_params: BTreeMap::new(),
            },
            ModelSubjectConfig {
                subject_id: "det-baseline".to_string(),
                display_name: "Deterministic Rule Baseline v1.0".to_string(),
                model_version: "1.0.0".to_string(),
                backend: BackendKind::DeterministicBaseline,
                endpoint_url: None,
                api_key_env: None,
                cli_command: None,
                temperature: 0.0,
                top_p: 1.0,
                max_tokens: 1024,
                max_tool_steps: 6,
                authorized: true,
                pricing: Some(PricingSchedule {
                    input_per_million_usd: 0.0,
                    output_per_million_usd: 0.0,
                    cached_input_per_million_usd: 0.0,
                }),
                extra_params: BTreeMap::new(),
            },
        ],
        default_resource_policy: ResourcePolicy::default(),
        storage_budget: StorageBudget::default(),
        contamination_cutoff_utc: "2026-06-01T00:00:00Z".to_string(),
        enable_mutation_testing: true,
        enable_rubric_judge: true,
        max_total_wall_secs: 600,
        offline_mode: true,
    }
}

/// Executes a full validated campaign over `catalog`, writing immutable suite snapshot,
/// executions, independent verdicts, leakage audit, statistical summary, markdown report,
/// and signed reproducibility manifest into `out_dir`.
pub fn run_campaign(
    catalog: &TaskCatalog,
    config: &CampaignConfig,
    out_dir: &Path,
    source_revision: &str,
    signer: &ReceiptSigner,
) -> BoResult<(CampaignSummary, ReproducibilityManifest)> {
    config.validate()?;
    catalog.verify_sealed_manifest(signer)?;

    fs::create_dir_all(out_dir).map_err(|source| BoError::Io {
        context: format!("create_dir_all {}", out_dir.display()),
        source,
    })?;

    // Persist suite snapshot so evidence bundles are self-contained and replayable.
    let suite_snap_dir = out_dir.join("suite_snapshot");
    catalog.save_to_dir(&suite_snap_dir)?;

    let tasks = catalog.filter_tasks(&config.split, None)?;
    if tasks.is_empty() {
        return Err(BoError::Validation {
            field: "split".to_string(),
            message: format!("no tasks matched split '{}'", config.split),
        });
    }

    // Check leakage across the full catalog prior to execution.
    let leakage_report = audit_suite_leakage(
        &catalog.suite_id,
        &catalog.tasks,
        &[],
        &config.contamination_cutoff_utc,
    )?;

    // Precompute deterministic per-task adversarial checks and mutation reports once per unique task.
    type AdvCacheEntry = (String, (bool, Vec<String>));
    let mut adv_by_task: BTreeMap<String, (bool, Vec<String>)> = BTreeMap::new();
    {
        let adv_results: Mutex<Vec<AdvCacheEntry>> = Mutex::new(Vec::new());
        let adv_err: Mutex<Option<BoError>> = Mutex::new(None);
        let worker_count = 6usize.min(tasks.len().max(1));
        let chunk_size = tasks.len().div_ceil(worker_count).max(1);
        let adv_results_ref = &adv_results;
        let adv_err_ref = &adv_err;
        std::thread::scope(|s| {
            for chunk in tasks.chunks(chunk_size) {
                s.spawn(move || {
                    for task in chunk {
                        if adv_err_ref.lock().unwrap().is_some() {
                            return;
                        }
                        match verify_task_adversarial_cases(task) {
                            Ok(rep) => {
                                adv_results_ref
                                    .lock()
                                    .unwrap()
                                    .push((task.task_id.clone(), rep));
                            }
                            Err(e) => {
                                *adv_err_ref.lock().unwrap() = Some(e);
                                return;
                            }
                        }
                    }
                });
            }
        });
        if let Some(e) = adv_err.into_inner().unwrap() {
            return Err(e);
        }
        for (tid, rep) in adv_results.into_inner().unwrap() {
            adv_by_task.insert(tid, rep);
        }
    }

    let mut mutation_by_task: BTreeMap<String, MutationReport> = BTreeMap::new();
    if config.enable_mutation_testing {
        let code_tasks: Vec<&TaskBundle> = tasks
            .iter()
            .filter(|t| matches!(t.domain, TaskDomain::CodeCreation | TaskDomain::RepoPatch))
            .collect();
        let mut_results: Mutex<Vec<(String, MutationReport)>> = Mutex::new(Vec::new());
        let mut_err: Mutex<Option<BoError>> = Mutex::new(None);
        let worker_count = 6usize.min(code_tasks.len().max(1));
        let chunk_size = code_tasks.len().div_ceil(worker_count).max(1);
        let mut_results_ref = &mut_results;
        let mut_err_ref = &mut_err;
        std::thread::scope(|s| {
            for chunk in code_tasks.chunks(chunk_size) {
                s.spawn(move || {
                    for task in chunk {
                        if mut_err_ref.lock().unwrap().is_some() {
                            return;
                        }
                        match run_mutation_analysis(task) {
                            Ok(rep) => {
                                mut_results_ref
                                    .lock()
                                    .unwrap()
                                    .push((task.task_id.clone(), rep));
                            }
                            Err(e) => {
                                *mut_err_ref.lock().unwrap() = Some(e);
                                return;
                            }
                        }
                    }
                });
            }
        });
        if let Some(e) = mut_err.into_inner().unwrap() {
            return Err(e);
        }
        for (tid, rep) in mut_results.into_inner().unwrap() {
            mutation_by_task.insert(tid, rep);
        }
    }

    // Load prior checkpoint if resuming an interrupted run.
    let exec_path = out_dir.join("executions.jsonl");
    let verd_path = out_dir.join("verdicts.jsonl");
    let ckpt_path = out_dir.join("checkpoint.json");

    let mut existing_execs: Vec<ExecutionRecord> = read_jsonl(&exec_path)?;
    let mut existing_verdicts: Vec<GradingVerdict> = read_jsonl(&verd_path)?;
    let mut completed_keys: BTreeSet<String> = existing_verdicts
        .iter()
        .map(|v| format!("{}::{}::{}", v.task_id, v.subject_id, v.seed))
        .collect();

    let mut jobs: Vec<(&TaskBundle, &ModelSubjectConfig, u64, usize)> = Vec::new();
    for task in &tasks {
        for subject in &config.subjects {
            for (s_idx, &seed) in config.seeds.iter().enumerate() {
                let key = format!("{}::{}::{}", task.task_id, subject.subject_id, seed);
                if !completed_keys.contains(&key) {
                    jobs.push((task, subject, seed, s_idx));
                }
            }
        }
    }

    let collected_execs: Mutex<Vec<ExecutionRecord>> = Mutex::new(Vec::with_capacity(jobs.len()));
    let collected_verds: Mutex<Vec<GradingVerdict>> = Mutex::new(Vec::with_capacity(jobs.len()));
    let job_err: Mutex<Option<BoError>> = Mutex::new(None);

    if !jobs.is_empty() {
        let workers = 6usize.min(jobs.len());
        let chunk_sz = jobs.len().div_ceil(workers).max(1);
        let execs_ref = &collected_execs;
        let verds_ref = &collected_verds;
        let job_err_ref = &job_err;
        let mut_map_ref = &mutation_by_task;
        let adv_map_ref = &adv_by_task;
        std::thread::scope(|s| {
            for chunk in jobs.chunks(chunk_sz) {
                s.spawn(move || {
                    for &(task, subject, seed, s_idx) in chunk {
                        if job_err_ref.lock().unwrap().is_some() {
                            return;
                        }
                        let exec = match execute_subject_on_task(
                            &config.campaign_id,
                            task,
                            subject,
                            seed,
                            s_idx,
                            signer,
                        ) {
                            Ok(e) => e,
                            Err(err) => {
                                *job_err_ref.lock().unwrap() = Some(err);
                                return;
                            }
                        };
                        let pre_adv = adv_map_ref.get(&task.task_id).cloned();
                        let mut verdict = match grade_submission_cached(
                            &config.campaign_id,
                            &exec.execution_id,
                            task,
                            &exec.submission,
                            false,
                            config.enable_rubric_judge,
                            "rubric-default",
                            signer,
                            pre_adv,
                        ) {
                            Ok(v) => v,
                            Err(err) => {
                                *job_err_ref.lock().unwrap() = Some(err);
                                return;
                            }
                        };
                        if let Some(mrep) = mut_map_ref.get(&task.task_id) {
                            verdict.mutation_report = Some(mrep.clone());
                            match sign_verdict(signer, &verdict) {
                                Ok(sig) => verdict.signature_hex = sig,
                                Err(err) => {
                                    *job_err_ref.lock().unwrap() = Some(err);
                                    return;
                                }
                            }
                        }
                        execs_ref.lock().unwrap().push(exec);
                        verds_ref.lock().unwrap().push(verdict);
                    }
                });
            }
        });
    }
    if let Some(err) = job_err.into_inner().unwrap() {
        return Err(err);
    }

    existing_execs.extend(collected_execs.into_inner().unwrap());
    existing_verdicts.extend(collected_verds.into_inner().unwrap());

    // Sort deterministically for reproducible file digests.
    existing_execs.sort_by(|a, b| {
        a.task_id
            .cmp(&b.task_id)
            .then(a.submission.subject_id.cmp(&b.submission.subject_id))
            .then(a.submission.seed.cmp(&b.submission.seed))
    });
    existing_verdicts.sort_by(|a, b| {
        a.task_id
            .cmp(&b.task_id)
            .then(a.subject_id.cmp(&b.subject_id))
            .then(a.seed.cmp(&b.seed))
    });

    for v in &existing_verdicts {
        completed_keys.insert(format!("{}::{}::{}", v.task_id, v.subject_id, v.seed));
    }

    write_jsonl(&exec_path, &existing_execs)?;
    write_jsonl(&verd_path, &existing_verdicts)?;
    atomic_write_json(
        &ckpt_path,
        &CampaignCheckpoint {
            campaign_id: config.campaign_id.clone(),
            completed_keys,
            updated_utc: Utc::now().to_rfc3339(),
        },
    )?;

    let human_cal = if config.enable_rubric_judge {
        Some(compute_human_calibration())
    } else {
        None
    };

    let summary = summarize_campaign(
        &config.campaign_id,
        &catalog.suite_id,
        &config.split,
        &config.pass_k_values,
        &existing_verdicts,
        human_cal,
        leakage_report.passed,
    );

    let cfg_path = out_dir.join("campaign_config.json");
    let leak_path = out_dir.join("leakage_report.json");
    let sum_path = out_dir.join("summary.json");
    atomic_write_json(&cfg_path, config)?;
    atomic_write_json(&leak_path, &leakage_report)?;
    atomic_write_json(&sum_path, &summary)?;

    let md_report = render_acceptance_markdown(&summary, &leakage_report);
    fs::write(out_dir.join("acceptance_summary.md"), &md_report).map_err(|source| BoError::Io {
        context: "write acceptance_summary.md".to_string(),
        source,
    })?;

    let seal = catalog
        .sealed_manifest
        .as_ref()
        .ok_or_else(|| BoError::VerificationFailed {
            check: "sealed_manifest".to_string(),
            detail: "missing sealed manifest".to_string(),
        })?;

    let manifest = build_reproducibility_manifest(
        config,
        &seal.merkle_root,
        &tasks,
        &cfg_path,
        &exec_path,
        &verd_path,
        &sum_path,
        &leak_path,
        source_revision,
        signer,
    )?;
    atomic_write_json(&out_dir.join("reproducibility_manifest.json"), &manifest)?;
    crate::audit_store::append_bundle_audit_event(
        out_dir,
        "campaign_completed",
        "bo-evidence",
        &config.campaign_id,
        &format!(
            "executions={} split={}",
            summary.total_executions, config.split
        ),
        signer,
    )?;

    Ok((summary, manifest))
}

#[allow(clippy::too_many_arguments)]
pub fn build_reproducibility_manifest(
    config: &CampaignConfig,
    suite_merkle_root: &str,
    tasks: &[TaskBundle],
    cfg_path: &Path,
    exec_path: &Path,
    verd_path: &Path,
    sum_path: &Path,
    leak_path: &Path,
    source_revision: &str,
    signer: &ReceiptSigner,
) -> BoResult<ReproducibilityManifest> {
    let mut grader_revs: BTreeSet<String> = BTreeSet::new();
    for t in tasks {
        grader_revs.insert(t.grader_revision.clone());
    }
    let cfg_hash = file_sha256(cfg_path)?;
    let exec_hash = file_sha256(exec_path)?;
    let verd_hash = file_sha256(verd_path)?;
    let sum_hash = file_sha256(sum_path)?;
    let leak_hash = file_sha256(leak_path)?;
    let revs: Vec<String> = grader_revs.into_iter().collect();

    let unsigned = serde_json::json!({
        "schema_version": "bo.manifest.v1",
        "campaign_id": config.campaign_id,
        "suite_id": config.suite_id,
        "suite_merkle_root": suite_merkle_root,
        "campaign_config_hash": cfg_hash,
        "executions_sha256": exec_hash,
        "verdicts_sha256": verd_hash,
        "summary_sha256": sum_hash,
        "leakage_report_sha256": leak_hash,
        "source_revision": source_revision,
        "rust_toolchain": "rustc-1.88.0-stable",
        "grader_revisions": revs,
        "offline_reproducible": config.offline_mode,
        "signing_key_id": signer.key_id(),
    });
    let signature_hex = signer.sign_canonical(&unsigned)?;
    Ok(ReproducibilityManifest {
        schema_version: "bo.manifest.v1".to_string(),
        campaign_id: config.campaign_id.clone(),
        suite_id: config.suite_id.clone(),
        suite_merkle_root: suite_merkle_root.to_string(),
        campaign_config_hash: cfg_hash,
        executions_sha256: exec_hash,
        verdicts_sha256: verd_hash,
        summary_sha256: sum_hash,
        leakage_report_sha256: leak_hash,
        source_revision: source_revision.to_string(),
        rust_toolchain: "rustc-1.88.0-stable".to_string(),
        grader_revisions: revs,
        offline_reproducible: config.offline_mode,
        signing_key_id: signer.key_id().to_string(),
        signature_hex,
    })
}

/// Judge-only rerun over an existing evidence bundle without re-executing models or sandboxes.
pub fn rejudge_campaign(
    bundle_dir: &Path,
    judge_id: &str,
    signer: &ReceiptSigner,
) -> BoResult<CampaignSummary> {
    let catalog = TaskCatalog::load_from_dir(&bundle_dir.join("suite_snapshot"))?;
    let task_map: BTreeMap<String, TaskBundle> = catalog
        .tasks
        .into_iter()
        .map(|t| (t.task_id.clone(), t))
        .collect();

    let execs: Vec<ExecutionRecord> = read_jsonl(&bundle_dir.join("executions.jsonl"))?;
    let exec_map: BTreeMap<String, ExecutionRecord> = execs
        .into_iter()
        .map(|e| (e.execution_id.clone(), e))
        .collect();
    let mut verdicts: Vec<GradingVerdict> = read_jsonl(&bundle_dir.join("verdicts.jsonl"))?;

    for v in &mut verdicts {
        if let (Some(task), Some(exec)) = (task_map.get(&v.task_id), exec_map.get(&v.execution_id))
        {
            let rubric = score_rubric(
                judge_id,
                task,
                v.status,
                v.track_scores.partial_credit,
                v.track_scores.edit_quality_score,
                &exec.submission.raw_response,
            );
            v.rubric_score = Some(rubric);
            v.signature_hex = sign_verdict(signer, v)?;
        }
    }
    write_jsonl(&bundle_dir.join("verdicts.jsonl"), &verdicts)?;

    let cfg_raw =
        fs::read_to_string(bundle_dir.join("campaign_config.json")).map_err(|source| {
            BoError::Io {
                context: "read campaign_config.json".to_string(),
                source,
            }
        })?;
    let cfg: CampaignConfig =
        serde_json::from_str(&cfg_raw).map_err(|source| BoError::Serialization {
            context: "decode campaign_config.json".to_string(),
            source,
        })?;
    let summary = summarize_campaign(
        &cfg.campaign_id,
        &cfg.suite_id,
        &cfg.split,
        &cfg.pass_k_values,
        &verdicts,
        Some(compute_human_calibration()),
        true,
    );
    atomic_write_json(&bundle_dir.join("summary.json"), &summary)?;
    crate::audit_store::append_bundle_audit_event(
        bundle_dir,
        "campaign_rejudged",
        judge_id,
        &cfg.campaign_id,
        "recomputed rubric scores without re-running models",
        signer,
    )?;
    Ok(summary)
}

/// Budgeted sandbox replay for a single `(task_id, subject_id, seed)` tuple using the exact
/// frozen task snapshot and recorded submission.
pub fn replay_single_verdict(
    bundle_dir: &Path,
    task_id: &str,
    subject_id: &str,
    seed: u64,
    signer: &ReceiptSigner,
) -> BoResult<GradingVerdict> {
    let catalog = TaskCatalog::load_from_dir(&bundle_dir.join("suite_snapshot"))?;
    let task = catalog
        .tasks
        .into_iter()
        .find(|t| t.task_id == task_id)
        .ok_or_else(|| BoError::NotFound {
            kind: "task".to_string(),
            id: task_id.to_string(),
        })?;
    let execs: Vec<ExecutionRecord> = read_jsonl(&bundle_dir.join("executions.jsonl"))?;
    let exec = execs
        .into_iter()
        .find(|e| {
            e.task_id == task_id
                && e.submission.subject_id == subject_id
                && e.submission.seed == seed
        })
        .ok_or_else(|| BoError::NotFound {
            kind: "execution".to_string(),
            id: format!("{task_id}:{subject_id}:{seed}"),
        })?;

    grade_submission(
        &exec.campaign_id,
        &exec.execution_id,
        &task,
        &exec.submission,
        true,
        true,
        "rubric-replay",
        signer,
    )
}

pub fn file_sha256(path: &Path) -> BoResult<String> {
    let bytes = fs::read(path).map_err(|source| BoError::Io {
        context: format!("read {}", path.display()),
        source,
    })?;
    Ok(sha256_bytes(&bytes))
}

pub fn read_jsonl<T: serde::de::DeserializeOwned>(path: &Path) -> BoResult<Vec<T>> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let raw = fs::read_to_string(path).map_err(|source| BoError::Io {
        context: format!("read_jsonl {}", path.display()),
        source,
    })?;
    let mut out = Vec::new();
    for (idx, line) in raw.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let item: T = serde_json::from_str(trimmed).map_err(|source| BoError::Serialization {
            context: format!("decode {} line {}", path.display(), idx + 1),
            source,
        })?;
        out.push(item);
    }
    Ok(out)
}

pub fn write_jsonl<T: serde::Serialize>(path: &Path, items: &[T]) -> BoResult<()> {
    let parent = path.parent().ok_or_else(|| BoError::Validation {
        field: "path".to_string(),
        message: "missing parent".to_string(),
    })?;
    fs::create_dir_all(parent).map_err(|source| BoError::Io {
        context: format!("create_dir_all {}", parent.display()),
        source,
    })?;
    let mut buf = String::new();
    for item in items {
        let line = serde_json::to_string(item).map_err(|source| BoError::Serialization {
            context: format!("encode jsonl {}", path.display()),
            source,
        })?;
        buf.push_str(&line);
        buf.push('\n');
    }
    let tmp = parent.join(format!(".tmp.{}", uuid::Uuid::new_v4()));
    fs::write(&tmp, buf.as_bytes()).map_err(|source| BoError::Io {
        context: format!("write temp jsonl {}", tmp.display()),
        source,
    })?;
    fs::rename(&tmp, path).map_err(|source| BoError::Io {
        context: format!("rename jsonl {}", path.display()),
        source,
    })?;
    Ok(())
}

/// Ensures canonical hash usage is referenced cleanly.
#[allow(dead_code)]
fn _canonical_check<T: serde::Serialize>(v: &T) -> BoResult<String> {
    canonical_sha256(v)
}

pub fn render_acceptance_markdown(
    summary: &CampaignSummary,
    leakage: &bo_domain::LeakageReport,
) -> String {
    let mut md = String::new();
    md.push_str(&format!("# Campaign Summary: {}\n\n", summary.campaign_id));
    md.push_str(&format!(
        "- Suite: `{}` (split `{}`)\n- Unique tasks: {}\n- Total executions: {}\n- Mean mutation score: {:.3}\n- Leakage audit passed: `{}` (exact={}, near={}, held_out_leaks={}, cutoff_violations={})\n\n",
        summary.suite_id,
        summary.split,
        summary.total_tasks,
        summary.total_executions,
        summary.mean_mutation_score,
        leakage.passed,
        leakage.exact_duplicates,
        leakage.near_duplicates,
        leakage.held_out_leaks,
        leakage.cutoff_violations
    ));
    if let Some(cal) = &summary.human_calibration {
        md.push_str(&format!(
            "- Human review calibration (`{}`): pairwise agreement {:.3}, Cohen kappa {:.3}, Spearman rho {:.3}\n\n",
            cal.calibration_set_id, cal.pairwise_agreement_rate, cal.cohens_kappa, cal.spearman_rho
        ));
    }
    md.push_str("## Subject Results\n\n");
    md.push_str("| Subject | Pass Rate | pass@1 (95% CI) | Partial Credit | Tokens (In/Out) | Mean Wall (ms) | False Completions |\n");
    md.push_str("| --- | ---: | ---: | ---: | ---: | ---: | ---: |\n");
    for s in &summary.subjects {
        let p1 = s
            .pass_at_k
            .first()
            .map(|p| format!("{:.3} [{:.3}, {:.3}]", p.estimate, p.ci.lower, p.ci.upper))
            .unwrap_or_else(|| "n/a".to_string());
        md.push_str(&format!(
            "| {} | {:.3} ({}/{}) | {} | {:.3} | {}/{} | {:.1} | {} |\n",
            s.subject_id,
            s.hard_pass_rate,
            s.passed_executions,
            s.total_executions,
            p1,
            s.mean_partial_credit,
            s.total_prompt_tokens,
            s.total_completion_tokens,
            s.mean_wall_time_ms,
            s.false_completion_count
        ));
    }
    md.push_str("\n## Paired Comparisons\n\n");
    md.push_str("| Pair | Paired N | A-only | B-only | Delta (A-B) | McNemar p |\n");
    md.push_str("| --- | ---: | ---: | ---: | ---: | ---: |\n");
    for c in &summary.paired_comparisons {
        md.push_str(&format!(
            "| {} vs {} | {} | {} | {} | {:+.3} [{:.3}, {:.3}] | {:.4} |\n",
            c.subject_a,
            c.subject_b,
            c.paired_task_count,
            c.a_only_wins,
            c.b_only_wins,
            c.rate_delta_a_minus_b,
            c.bootstrap_delta_ci.lower,
            c.bootstrap_delta_ci.upper,
            c.mcnemar_p_value
        ));
    }
    md
}
