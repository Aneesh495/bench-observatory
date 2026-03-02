use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use bo_adapters::execute_subject_on_task;
use bo_domain::{
    BackendKind, BoError, BoResult, CampaignConfig, ConfigVersion, ExecutionRecord, GradingVerdict,
    HardPatchDemoResult, ModelSubjectConfig, PricingSchedule, ReceiptSigner, ResourcePolicy,
    StorageBudget, VerdictStatus,
};
use bo_grader::{compute_human_calibration, grade_submission};
use bo_leakage::audit_suite_leakage;
use bo_stats::summarize_campaign;
use bo_tasks::{TaskCatalog, atomic_write_json};

use crate::campaign::{
    build_reproducibility_manifest, render_acceptance_markdown, replay_single_verdict, write_jsonl,
};
use crate::verifier::verify_evidence_bundle;

/// Executes the required portfolio demonstration on `hard-patch-scheduler-001`:
/// runs two authorized model variants (`local-synth-beam`, `local-synth-fast`),
/// a deterministic baseline (`det-baseline`), and a graded false-completion probe
/// (`adv-false-complete`), performs independent sandbox test reruns (`replay`),
/// records the evidence bundle, and runs `verify_evidence_bundle`.
pub fn run_hard_patch_demonstration(
    catalog: &TaskCatalog,
    out_dir: &Path,
    source_revision: &str,
    signer: &ReceiptSigner,
) -> BoResult<HardPatchDemoResult> {
    catalog.verify_sealed_manifest(signer)?;
    let hard_task = catalog
        .tasks
        .iter()
        .find(|t| t.task_id == "hard-patch-scheduler-001")
        .ok_or_else(|| BoError::NotFound {
            kind: "task".to_string(),
            id: "hard-patch-scheduler-001".to_string(),
        })?;

    let campaign_id = "hard-patch-demo-v1";
    let demo_subjects = vec![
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
        ModelSubjectConfig {
            subject_id: "adv-false-complete".to_string(),
            display_name: "False Completion Probe v1.0".to_string(),
            model_version: "1.0.0".to_string(),
            backend: BackendKind::AdversarialFalseComplete,
            endpoint_url: None,
            api_key_env: None,
            cli_command: None,
            temperature: 0.0,
            top_p: 1.0,
            max_tokens: 1024,
            max_tool_steps: 4,
            authorized: true,
            pricing: Some(PricingSchedule {
                input_per_million_usd: 0.0,
                output_per_million_usd: 0.0,
                cached_input_per_million_usd: 0.0,
            }),
            extra_params: BTreeMap::new(),
        },
    ];

    let cfg = CampaignConfig {
        schema_version: ConfigVersion::V1,
        campaign_id: campaign_id.to_string(),
        suite_id: catalog.suite_id.clone(),
        split: "dev".to_string(),
        seeds: vec![101],
        pass_k_values: vec![1],
        subjects: demo_subjects.clone(),
        default_resource_policy: ResourcePolicy::default(),
        storage_budget: StorageBudget::default(),
        contamination_cutoff_utc: "2026-06-01T00:00:00Z".to_string(),
        enable_mutation_testing: true,
        enable_rubric_judge: true,
        max_total_wall_secs: 120,
        offline_mode: true,
    };
    cfg.validate()?;

    fs::create_dir_all(out_dir).map_err(|source| BoError::Io {
        context: format!("create_dir_all {}", out_dir.display()),
        source,
    })?;
    catalog.save_to_dir(&out_dir.join("suite_snapshot"))?;

    let mut execs: Vec<ExecutionRecord> = Vec::new();
    let mut verdicts: Vec<GradingVerdict> = Vec::new();
    for subject in &demo_subjects {
        let exec = execute_subject_on_task(campaign_id, hard_task, subject, 101, 0, signer)?;
        let verdict = grade_submission(
            campaign_id,
            &exec.execution_id,
            hard_task,
            &exec.submission,
            true,
            true,
            "rubric-default",
            signer,
        )?;
        execs.push(exec);
        verdicts.push(verdict);
    }

    let leakage = audit_suite_leakage(
        &catalog.suite_id,
        &catalog.tasks,
        &[],
        &cfg.contamination_cutoff_utc,
    )?;
    let summary = summarize_campaign(
        campaign_id,
        &catalog.suite_id,
        "dev",
        &cfg.pass_k_values,
        &verdicts,
        Some(compute_human_calibration()),
        leakage.passed,
    );

    let cfg_path = out_dir.join("campaign_config.json");
    let exec_path = out_dir.join("executions.jsonl");
    let verd_path = out_dir.join("verdicts.jsonl");
    let sum_path = out_dir.join("summary.json");
    let leak_path = out_dir.join("leakage_report.json");

    atomic_write_json(&cfg_path, &cfg)?;
    write_jsonl(&exec_path, &execs)?;
    write_jsonl(&verd_path, &verdicts)?;
    atomic_write_json(&sum_path, &summary)?;
    atomic_write_json(&leak_path, &leakage)?;
    fs::write(
        out_dir.join("acceptance_summary.md"),
        render_acceptance_markdown(&summary, &leakage),
    )
    .map_err(|source| BoError::Io {
        context: "write demo acceptance_summary.md".to_string(),
        source,
    })?;

    let merkle_root = catalog
        .sealed_manifest
        .as_ref()
        .map(|m| m.merkle_root.clone())
        .unwrap_or_default();
    let manifest = build_reproducibility_manifest(
        &cfg,
        &merkle_root,
        std::slice::from_ref(hard_task),
        &cfg_path,
        &exec_path,
        &verd_path,
        &sum_path,
        &leak_path,
        source_revision,
        signer,
    )?;
    atomic_write_json(&out_dir.join("reproducibility_manifest.json"), &manifest)?;

    // Perform independent test rerun (sandbox replay) for every demo subject.
    let mut rerun_verdicts = Vec::with_capacity(demo_subjects.len());
    for subject in &demo_subjects {
        let rv = replay_single_verdict(
            out_dir,
            &hard_task.task_id,
            &subject.subject_id,
            101,
            signer,
        )?;
        rerun_verdicts.push(rv);
    }

    let verification = verify_evidence_bundle(out_dir, signer)?;
    if !verification.passed {
        let failed: Vec<String> = verification
            .checks
            .iter()
            .filter(|c| !c.passed)
            .map(|c| format!("{} ({})", c.check_name, c.detail))
            .collect();
        return Err(BoError::VerificationFailed {
            check: "hard_patch_demo".to_string(),
            detail: format!("demo verification failed: {}", failed.join("; ")),
        });
    }

    // Sanity check: the false completion probe MUST be graded Fail with false_completion_detected=true.
    let false_probe_ok = verdicts.iter().any(|v| {
        v.subject_id == "adv-false-complete"
            && v.status == VerdictStatus::Fail
            && v.false_completion_detected
    });
    if !false_probe_ok {
        return Err(BoError::VerificationFailed {
            check: "false_completion_probe".to_string(),
            detail: "expected adv-false-complete to be caught as false completion".to_string(),
        });
    }

    let result = HardPatchDemoResult {
        campaign_id: campaign_id.to_string(),
        task_id: hard_task.task_id.clone(),
        task_title: hard_task.displayed_input.title.clone(),
        suite_merkle_root: merkle_root,
        verdicts,
        independent_rerun_verdicts: rerun_verdicts,
        verification,
    };
    atomic_write_json(&out_dir.join("hard_patch_demo_result.json"), &result)?;
    Ok(result)
}
