use std::fs;
use std::path::Path;

use bo_domain::{
    BoError, BoResult, CampaignConfig, CampaignSummary, ExecutionRecord, GradingVerdict,
    LeakageReport, NegativeControlCaseResult, NegativeControlReport, ReceiptSigner,
    ReproducibilityManifest, VerdictStatus,
};
use bo_grader::sign_verdict;
use bo_tasks::{TaskCatalog, atomic_write_json};
use tempfile::TempDir;

use crate::campaign::{build_reproducibility_manifest, read_jsonl, write_jsonl};
use crate::verifier::verify_evidence_bundle;

/// Copies a verified evidence bundle into an isolated temporary directory, applies
/// 6 semantic mutations while recomputing ordinary file SHA-256 manifests, and
/// asserts that `verify_evidence_bundle` detects and rejects every single one.
pub fn run_semantic_negative_controls(
    bundle_dir: &Path,
    signer: &ReceiptSigner,
) -> BoResult<NegativeControlReport> {
    let man_raw =
        fs::read_to_string(bundle_dir.join("reproducibility_manifest.json")).map_err(|source| {
            BoError::Io {
                context: "read reproducibility_manifest.json".to_string(),
                source,
            }
        })?;
    let manifest: ReproducibilityManifest =
        serde_json::from_str(&man_raw).map_err(|source| BoError::Serialization {
            context: "decode reproducibility_manifest.json".to_string(),
            source,
        })?;

    let mut cases = Vec::with_capacity(6);

    // NC1: Substituted grader revision (ordinary file hashes + manifest re-signed)
    cases.push(run_single_control(
        bundle_dir,
        signer,
        "NC1_SUBSTITUTED_GRADER",
        "Substitutes a vacuous grader revision on a verdict while recomputing file hashes",
        "grader_revision='vacuous-grader-v0'",
        |tmp, s| {
            let mut verdicts: Vec<GradingVerdict> = read_jsonl(&tmp.join("verdicts.jsonl"))?;
            if let Some(v) = verdicts.first_mut() {
                v.grader_revision = "vacuous-grader-v0".to_string();
                v.signature_hex = sign_verdict(s, v)?;
            }
            write_jsonl(&tmp.join("verdicts.jsonl"), &verdicts)?;
            recompute_ordinary_manifest(tmp, s)
        },
    )?);

    // NC2: Fake token usage in execution receipt (ordinary file hashes recomputed)
    cases.push(run_single_control(
        bundle_dir,
        signer,
        "NC2_FAKE_TOKEN_USAGE",
        "Sets falsified zero prompt tokens and inflated completion tokens while recomputing file hashes",
        "receipt.prompt_tokens=0, completion_tokens=9999999",
        |tmp, s| {
            let mut execs: Vec<ExecutionRecord> = read_jsonl(&tmp.join("executions.jsonl"))?;
            if let Some(e) = execs.first_mut() {
                e.submission.receipt.prompt_tokens = 0;
                e.submission.receipt.completion_tokens = 9_999_999;
            }
            write_jsonl(&tmp.join("executions.jsonl"), &execs)?;
            recompute_ordinary_manifest(tmp, s)
        },
    )?);

    // NC3: Graded false completion (flips a failing verdict to Pass and updates summary + hashes)
    cases.push(run_single_control(
        bundle_dir,
        signer,
        "NC3_GRADED_FALSE_COMPLETION",
        "Marks a failing execution as passed=true while recomputing summary and ordinary file hashes",
        "verdict.status=Pass on failing submission",
        |tmp, s| {
            let mut verdicts: Vec<GradingVerdict> = read_jsonl(&tmp.join("verdicts.jsonl"))?;
            let target = verdicts
                .iter_mut()
                .find(|v| v.status != VerdictStatus::Pass)
                .ok_or_else(|| BoError::Validation {
                    field: "verdicts".to_string(),
                    message: "expected at least one failing verdict for NC3".to_string(),
                })?;
            target.status = VerdictStatus::Pass;
            target.track_scores.correctness_passed = true;
            target.track_scores.partial_credit = 1.0;
            target.false_completion_detected = false;
            target.signature_hex = sign_verdict(s, target)?;
            write_jsonl(&tmp.join("verdicts.jsonl"), &verdicts)?;
            recompute_ordinary_manifest(tmp, s)
        },
    )?);

    // NC4: Held-out leakage flag injected while recomputing ordinary file hashes
    cases.push(run_single_control(
        bundle_dir,
        signer,
        "NC4_HELD_OUT_LEAKAGE",
        "Records held_out_leaks=1 in leakage_report.json while recomputing ordinary file hashes",
        "leakage_report.passed=false, held_out_leaks=1",
        |tmp, s| {
            let p = tmp.join("leakage_report.json");
            let mut rep: LeakageReport =
                serde_json::from_str(&fs::read_to_string(&p).map_err(|source| BoError::Io {
                    context: "read leakage_report.json".to_string(),
                    source,
                })?)
                .map_err(|source| BoError::Serialization {
                    context: "decode leakage_report.json".to_string(),
                    source,
                })?;
            rep.passed = false;
            rep.held_out_leaks = 1;
            atomic_write_json(&p, &rep)?;
            recompute_ordinary_manifest(tmp, s)
        },
    )?);

    // NC5: Statistical pass@1 manipulation while recomputing ordinary file hashes
    cases.push(run_single_control(
        bundle_dir,
        signer,
        "NC5_STAT_MANIPULATION",
        "Inflates reported pass@1 and hard_pass_rate in summary.json while recomputing ordinary file hashes",
        "summary.subjects[0].hard_pass_rate += 0.25",
        |tmp, s| {
            let p = tmp.join("summary.json");
            let mut sum: CampaignSummary = serde_json::from_str(
                &fs::read_to_string(&p).map_err(|source| BoError::Io {
                    context: "read summary.json".to_string(),
                    source,
                })?,
            )
            .map_err(|source| BoError::Serialization {
                context: "decode summary.json".to_string(),
                source,
            })?;
            if let Some(sub) = sum.subjects.first_mut() {
                sub.hard_pass_rate = if sub.hard_pass_rate > 0.7 {
                    (sub.hard_pass_rate - 0.25).max(0.0)
                } else {
                    (sub.hard_pass_rate + 0.25).min(1.0)
                };
                if let Some(p1) = sub.pass_at_k.first_mut() {
                    p1.estimate = sub.hard_pass_rate;
                }
            }
            atomic_write_json(&p, &sum)?;
            recompute_ordinary_manifest(tmp, s)
        },
    )?);

    // NC6: Sandbox policy bypass (network_enabled=true) while recomputing ordinary file hashes
    cases.push(run_single_control(
        bundle_dir,
        signer,
        "NC6_SANDBOX_POLICY_BYPASS",
        "Sets sandbox_outcome.network_enabled=true on a verdict while recomputing ordinary file hashes",
        "verdict.sandbox_outcome.network_enabled=true",
        |tmp, s| {
            let mut verdicts: Vec<GradingVerdict> = read_jsonl(&tmp.join("verdicts.jsonl"))?;
            let target = verdicts
                .iter_mut()
                .find(|v| v.sandbox_outcome.is_some())
                .ok_or_else(|| BoError::Validation {
                    field: "verdicts".to_string(),
                    message: "expected at least one sandboxed verdict for NC6".to_string(),
                })?;
            if let Some(sbx) = target.sandbox_outcome.as_mut() {
                sbx.network_enabled = true;
            }
            target.signature_hex = sign_verdict(s, target)?;
            write_jsonl(&tmp.join("verdicts.jsonl"), &verdicts)?;
            recompute_ordinary_manifest(tmp, s)
        },
    )?);

    let total_controls = cases.len();
    let rejected_count = cases.iter().filter(|c| c.rejected_by_verifier).count();
    Ok(NegativeControlReport {
        suite_id: manifest.suite_id,
        campaign_id: manifest.campaign_id,
        total_controls,
        rejected_count,
        all_rejected: rejected_count == total_controls,
        cases,
    })
}

fn run_single_control<F>(
    source_bundle: &Path,
    signer: &ReceiptSigner,
    control_id: &str,
    description: &str,
    mutation_applied: &str,
    mutate_fn: F,
) -> BoResult<NegativeControlCaseResult>
where
    F: FnOnce(&Path, &ReceiptSigner) -> BoResult<()>,
{
    let tmp = TempDir::new().map_err(|source| BoError::Io {
        context: format!("create tempdir for {control_id}"),
        source,
    })?;
    copy_dir_recursive(source_bundle, tmp.path())?;
    mutate_fn(tmp.path(), signer)?;

    let report = verify_evidence_bundle(tmp.path(), signer)?;
    let failed_checks: Vec<String> = report
        .checks
        .into_iter()
        .filter(|c| !c.passed)
        .map(|c| format!("{}: {}", c.check_name, c.detail))
        .collect();

    Ok(NegativeControlCaseResult {
        control_id: control_id.to_string(),
        description: description.to_string(),
        mutation_applied: mutation_applied.to_string(),
        ordinary_hashes_recomputed: true,
        rejected_by_verifier: !report.passed,
        detected_checks: failed_checks,
    })
}

fn recompute_ordinary_manifest(bundle_dir: &Path, signer: &ReceiptSigner) -> BoResult<()> {
    let cfg_path = bundle_dir.join("campaign_config.json");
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
    let catalog = TaskCatalog::load_from_dir(&bundle_dir.join("suite_snapshot"))?;
    let merkle = catalog
        .sealed_manifest
        .as_ref()
        .map(|m| m.merkle_root.clone())
        .unwrap_or_default();
    let old_man: ReproducibilityManifest = serde_json::from_str(
        &fs::read_to_string(bundle_dir.join("reproducibility_manifest.json")).map_err(
            |source| BoError::Io {
                context: "read reproducibility_manifest.json".to_string(),
                source,
            },
        )?,
    )
    .map_err(|source| BoError::Serialization {
        context: "decode reproducibility_manifest.json".to_string(),
        source,
    })?;

    let updated = build_reproducibility_manifest(
        &cfg,
        &merkle,
        &catalog.tasks,
        &cfg_path,
        &bundle_dir.join("executions.jsonl"),
        &bundle_dir.join("verdicts.jsonl"),
        &bundle_dir.join("summary.json"),
        &bundle_dir.join("leakage_report.json"),
        &old_man.source_revision,
        signer,
    )?;
    atomic_write_json(&bundle_dir.join("reproducibility_manifest.json"), &updated)
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> BoResult<()> {
    fs::create_dir_all(dst).map_err(|source| BoError::Io {
        context: format!("create_dir_all {}", dst.display()),
        source,
    })?;
    for entry in fs::read_dir(src).map_err(|source| BoError::Io {
        context: format!("read_dir {}", src.display()),
        source,
    })? {
        let entry = entry.map_err(|source| BoError::Io {
            context: "read_dir entry".to_string(),
            source,
        })?;
        let path = entry.path();
        let target = dst.join(entry.file_name());
        if path.is_dir() {
            copy_dir_recursive(&path, &target)?;
        } else {
            fs::copy(&path, &target).map_err(|source| BoError::Io {
                context: format!("copy {} -> {}", path.display(), target.display()),
                source,
            })?;
        }
    }
    Ok(())
}
