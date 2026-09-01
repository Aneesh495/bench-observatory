use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use bo_adapters::verify_sampling_receipt;
use bo_domain::{
    BoError, BoResult, CampaignConfig, CampaignSummary, ErrorCategory, ExecutionRecord,
    GradingVerdict, LeakageReport, ReceiptSigner, ReproducibilityManifest, TaskBundle,
    VerdictStatus, VerificationCheck, VerificationReport,
};
use bo_grader::{
    compute_human_calibration, grade_submission_cached, verify_task_adversarial_cases,
    verify_verdict_signature,
};
use bo_stats::summarize_campaign;
use bo_tasks::TaskCatalog;
use chrono::Utc;

use crate::campaign::{file_sha256, read_jsonl};

/// Independently verifies an evidence bundle:
/// 1. Sealed suite Merkle root & task content hashes.
/// 2. Reproducibility manifest signature & file SHA-256 bindings.
/// 3. Sampling receipt HMAC signatures & token sanity invariants.
/// 4. Verdict HMAC signatures, grader revisions, and sandbox network isolation.
/// 5. Leakage & contamination gate.
/// 6. Independent statistical recomputation of pass@k and pass counts.
/// 7. Independent sandbox re-execution of decisive task samples.
pub fn verify_evidence_bundle(
    bundle_dir: &Path,
    signer: &ReceiptSigner,
) -> BoResult<VerificationReport> {
    let mut checks = Vec::new();

    let cfg_path = bundle_dir.join("campaign_config.json");
    let exec_path = bundle_dir.join("executions.jsonl");
    let verd_path = bundle_dir.join("verdicts.jsonl");
    let sum_path = bundle_dir.join("summary.json");
    let leak_path = bundle_dir.join("leakage_report.json");
    let man_path = bundle_dir.join("reproducibility_manifest.json");
    let snap_dir = bundle_dir.join("suite_snapshot");

    let manifest_raw = fs::read_to_string(&man_path).map_err(|source| BoError::Io {
        context: format!("read {}", man_path.display()),
        source,
    })?;
    let manifest: ReproducibilityManifest =
        serde_json::from_str(&manifest_raw).map_err(|source| BoError::Serialization {
            context: "decode reproducibility_manifest.json".to_string(),
            source,
        })?;

    // Check 1: Manifest HMAC signature
    let unsigned_manifest = serde_json::json!({
        "schema_version": manifest.schema_version,
        "campaign_id": manifest.campaign_id,
        "suite_id": manifest.suite_id,
        "suite_merkle_root": manifest.suite_merkle_root,
        "campaign_config_hash": manifest.campaign_config_hash,
        "executions_sha256": manifest.executions_sha256,
        "verdicts_sha256": manifest.verdicts_sha256,
        "summary_sha256": manifest.summary_sha256,
        "leakage_report_sha256": manifest.leakage_report_sha256,
        "source_revision": manifest.source_revision,
        "rust_toolchain": manifest.rust_toolchain,
        "grader_revisions": manifest.grader_revisions,
        "offline_reproducible": manifest.offline_reproducible,
        "signing_key_id": manifest.signing_key_id,
    });
    let sig_ok = signer.verify_canonical(&unsigned_manifest, &manifest.signature_hex)?;
    checks.push(VerificationCheck {
        check_name: "manifest_hmac_signature".to_string(),
        passed: sig_ok,
        detail: if sig_ok {
            "reproducibility_manifest.json signature valid".to_string()
        } else {
            "reproducibility_manifest.json signature mismatch".to_string()
        },
        error_category: if sig_ok {
            ErrorCategory::None
        } else {
            ErrorCategory::TamperDetected
        },
    });

    // Check 2: File SHA-256 bindings
    let hashes_ok = file_sha256(&cfg_path)? == manifest.campaign_config_hash
        && file_sha256(&exec_path)? == manifest.executions_sha256
        && file_sha256(&verd_path)? == manifest.verdicts_sha256
        && file_sha256(&sum_path)? == manifest.summary_sha256
        && file_sha256(&leak_path)? == manifest.leakage_report_sha256;
    checks.push(VerificationCheck {
        check_name: "artifact_sha256_bindings".to_string(),
        passed: hashes_ok,
        detail: if hashes_ok {
            "all bundle artifact SHA-256 digests match manifest".to_string()
        } else {
            "one or more bundle files diverged from manifest SHA-256".to_string()
        },
        error_category: if hashes_ok {
            ErrorCategory::None
        } else {
            ErrorCategory::TamperDetected
        },
    });

    // Check 3: Sealed suite integrity
    let catalog = TaskCatalog::load_from_dir(&snap_dir)?;
    let seal_res = catalog.verify_sealed_manifest(signer);
    let seal_root_matches = catalog
        .sealed_manifest
        .as_ref()
        .is_some_and(|m| m.merkle_root == manifest.suite_merkle_root);
    let seal_ok = seal_res.is_ok() && seal_root_matches;
    checks.push(VerificationCheck {
        check_name: "sealed_suite_merkle_integrity".to_string(),
        passed: seal_ok,
        detail: match seal_res {
            Ok(()) if seal_root_matches => {
                format!("sealed Merkle root {} verified", manifest.suite_merkle_root)
            }
            Ok(()) => "suite Merkle root does not match manifest".to_string(),
            Err(e) => e.to_string(),
        },
        error_category: if seal_ok {
            ErrorCategory::None
        } else {
            ErrorCategory::TamperDetected
        },
    });

    let cfg: CampaignConfig = serde_json::from_str(&fs::read_to_string(&cfg_path).map_err(
        |source| BoError::Io {
            context: "read campaign_config.json".to_string(),
            source,
        },
    )?)
    .map_err(|source| BoError::Serialization {
        context: "decode campaign_config.json".to_string(),
        source,
    })?;
    let leakage: LeakageReport = serde_json::from_str(&fs::read_to_string(&leak_path).map_err(
        |source| BoError::Io {
            context: "read leakage_report.json".to_string(),
            source,
        },
    )?)
    .map_err(|source| BoError::Serialization {
        context: "decode leakage_report.json".to_string(),
        source,
    })?;
    let summary: CampaignSummary = serde_json::from_str(&fs::read_to_string(&sum_path).map_err(
        |source| BoError::Io {
            context: "read summary.json".to_string(),
            source,
        },
    )?)
    .map_err(|source| BoError::Serialization {
        context: "decode summary.json".to_string(),
        source,
    })?;
    let execs: Vec<ExecutionRecord> = read_jsonl(&exec_path)?;
    let verdicts: Vec<GradingVerdict> = read_jsonl(&verd_path)?;

    let task_map: BTreeMap<String, TaskBundle> = catalog
        .tasks
        .into_iter()
        .map(|t| (t.task_id.clone(), t))
        .collect();
    let exec_map: BTreeMap<String, &ExecutionRecord> =
        execs.iter().map(|e| (e.execution_id.clone(), e)).collect();

    // Check 4: Leakage & contamination gate
    let leak_ok = leakage.passed && leakage.held_out_leaks == 0 && leakage.cutoff_violations == 0;
    checks.push(VerificationCheck {
        check_name: "leakage_and_cutoff_gate".to_string(),
        passed: leak_ok,
        detail: format!(
            "passed={}, held_out_leaks={}, cutoff_violations={}",
            leakage.passed, leakage.held_out_leaks, leakage.cutoff_violations
        ),
        error_category: if leak_ok {
            ErrorCategory::None
        } else {
            ErrorCategory::PolicyViolation
        },
    });

    // Check 5: Sampling receipt signatures & token accounting invariants
    let mut receipt_sig_failures = 0usize;
    let mut token_invariant_failures = 0usize;
    for ex in &execs {
        if !verify_sampling_receipt(signer, &ex.submission.receipt)? {
            receipt_sig_failures += 1;
        }
        let pt = ex.submission.receipt.prompt_tokens;
        let ct = ex.submission.receipt.completion_tokens;
        if pt == 0 || pt > 1_000_000 || ct > 1_000_000 {
            token_invariant_failures += 1;
        }
        if ex.submission.receipt.total_tokens() != pt + ct {
            token_invariant_failures += 1;
        }
    }
    let receipts_ok = receipt_sig_failures == 0 && token_invariant_failures == 0;
    checks.push(VerificationCheck {
        check_name: "sampling_receipts_and_token_bounds".to_string(),
        passed: receipts_ok,
        detail: format!(
            "checked {} receipts (sig_failures={}, token_failures={})",
            execs.len(),
            receipt_sig_failures,
            token_invariant_failures
        ),
        error_category: if receipts_ok {
            ErrorCategory::None
        } else {
            ErrorCategory::TamperDetected
        },
    });

    // Check 6: Verdict signatures, grader revision match, and sandbox isolation invariants
    let mut verdict_sig_failures = 0usize;
    let mut grader_mismatch = 0usize;
    let mut network_bypass = 0usize;
    let mut token_cross_mismatch = 0usize;

    for v in &verdicts {
        if !verify_verdict_signature(signer, v)? {
            verdict_sig_failures += 1;
        }
        if let Some(task) = task_map.get(&v.task_id)
            && (v.grader_revision != task.grader_revision
                || v.task_bundle_hash != task.hashes.bundle_hash)
        {
            grader_mismatch += 1;
        }
        if let Some(sbx) = &v.sandbox_outcome
            && sbx.network_enabled
        {
            network_bypass += 1;
        }
        if let Some(ex) = exec_map.get(&v.execution_id)
            && v.track_scores.total_tokens != ex.submission.receipt.total_tokens()
        {
            token_cross_mismatch += 1;
        }
    }
    let verdict_invariants_ok = verdict_sig_failures == 0
        && grader_mismatch == 0
        && network_bypass == 0
        && token_cross_mismatch == 0;
    checks.push(VerificationCheck {
        check_name: "verdict_signatures_grader_and_sandbox_policy".to_string(),
        passed: verdict_invariants_ok,
        detail: format!(
            "verdicts={}, sig_fail={}, grader_mismatch={}, network_bypass={}, token_mismatch={}",
            verdicts.len(),
            verdict_sig_failures,
            grader_mismatch,
            network_bypass,
            token_cross_mismatch
        ),
        error_category: if verdict_invariants_ok {
            ErrorCategory::None
        } else if network_bypass > 0 {
            ErrorCategory::NetworkBlocked
        } else {
            ErrorCategory::TamperDetected
        },
    });

    // Check 7: Independent statistical recomputation of pass@k and pass rates
    let recomputed = summarize_campaign(
        &cfg.campaign_id,
        &cfg.suite_id,
        &cfg.split,
        &cfg.pass_k_values,
        &verdicts,
        if cfg.enable_rubric_judge {
            Some(compute_human_calibration())
        } else {
            None
        },
        leakage.passed,
    );
    let mut stats_ok = recomputed.total_executions == summary.total_executions
        && recomputed.subjects.len() == summary.subjects.len();
    if stats_ok {
        for (a, b) in recomputed.subjects.iter().zip(summary.subjects.iter()) {
            if a.subject_id != b.subject_id
                || a.passed_executions != b.passed_executions
                || (a.hard_pass_rate - b.hard_pass_rate).abs() > 1e-6
                || a.false_completion_count != b.false_completion_count
            {
                stats_ok = false;
                break;
            }
            for (pa, pb) in a.pass_at_k.iter().zip(b.pass_at_k.iter()) {
                if pa.k != pb.k || (pa.estimate - pb.estimate).abs() > 1e-6 {
                    stats_ok = false;
                    break;
                }
            }
        }
    }
    checks.push(VerificationCheck {
        check_name: "statistical_recomputation".to_string(),
        passed: stats_ok,
        detail: if stats_ok {
            "recomputed pass rates, pass@k, and false-completion counts match summary.json"
                .to_string()
        } else {
            "summary.json statistics disagree with recomputation from verdicts.jsonl".to_string()
        },
        error_category: if stats_ok {
            ErrorCategory::None
        } else {
            ErrorCategory::TamperDetected
        },
    });

    // Check 8: Independent decisive sandbox & grader re-execution check
    let mut decisive_checked = 0usize;
    let mut decisive_mismatches = 0usize;
    let step = (verdicts.len() / 24).max(1);
    let mut fc_indices: Vec<usize> = verdicts
        .iter()
        .enumerate()
        .filter_map(|(i, v)| v.false_completion_detected.then_some(i))
        .collect();
    if fc_indices.len() > 12 {
        let fc_step = fc_indices.len() / 12;
        fc_indices = fc_indices
            .into_iter()
            .step_by(fc_step.max(1))
            .take(12)
            .collect();
    }
    let fc_set: std::collections::BTreeSet<usize> = fc_indices.into_iter().collect();
    let mut adv_cache: BTreeMap<String, (bool, Vec<String>)> = BTreeMap::new();

    for (idx, v) in verdicts.iter().enumerate() {
        let is_decisive = idx % step == 0 || fc_set.contains(&idx);
        if !is_decisive {
            continue;
        }
        if let (Some(task), Some(ex)) = (task_map.get(&v.task_id), exec_map.get(&v.execution_id)) {
            let adv = if let Some(cached) = adv_cache.get(&task.task_id) {
                cached.clone()
            } else {
                let res = verify_task_adversarial_cases(task)?;
                adv_cache.insert(task.task_id.clone(), res.clone());
                res
            };
            let regraded = grade_submission_cached(
                &cfg.campaign_id,
                &ex.execution_id,
                task,
                &ex.submission,
                false,
                false,
                "verify-regrader",
                signer,
                Some(adv),
            )?;
            decisive_checked += 1;
            let orig_pass = v.status == VerdictStatus::Pass;
            let re_pass = regraded.status == VerdictStatus::Pass;
            if orig_pass != re_pass
                || v.false_completion_detected != regraded.false_completion_detected
            {
                decisive_mismatches += 1;
            }
        }
    }
    let decisive_ok = decisive_checked > 0 && decisive_mismatches == 0;
    checks.push(VerificationCheck {
        check_name: "independent_decisive_regrading".to_string(),
        passed: decisive_ok,
        detail: format!(
            "re-graded {decisive_checked} decisive executions in fresh sandboxes (mismatches={decisive_mismatches})"
        ),
        error_category: if decisive_ok {
            ErrorCategory::None
        } else {
            ErrorCategory::TamperDetected
        },
    });

    let checks_run = checks.len();
    let checks_failed = checks.iter().filter(|c| !c.passed).count();
    Ok(VerificationReport {
        schema_version: "bo.verify.v1".to_string(),
        campaign_id: cfg.campaign_id,
        bundle_dir: bundle_dir.display().to_string(),
        verified_utc: Utc::now().to_rfc3339(),
        passed: checks_failed == 0,
        checks_run,
        checks_failed,
        checks,
    })
}
