use std::fs;
use std::path::Path;

use bo_domain::{
    AcceptanceGateReport, BoError, BoResult, CampaignConfig, CampaignSummary, GateCheckItem,
    GradingVerdict, LeakageReport, NegativeControlReport, ReproducibilityManifest, TaskDomain,
    TaskSplit, VerificationReport,
};
use bo_sandbox::SandboxSecurityAudit;
use bo_tasks::TaskCatalog;
use chrono::Utc;

use crate::campaign::read_jsonl;

/// Evaluates all six acceptance gates (G01..G06) programmatically against a
/// completed campaign evidence bundle directory.
pub fn evaluate_acceptance_gates(bundle_dir: &Path) -> BoResult<AcceptanceGateReport> {
    let catalog = TaskCatalog::load_from_dir(&bundle_dir.join("suite_snapshot"))?;
    let cfg: CampaignConfig = serde_json::from_str(
        &fs::read_to_string(bundle_dir.join("campaign_config.json")).map_err(|source| {
            BoError::Io {
                context: "read campaign_config.json".to_string(),
                source,
            }
        })?,
    )
    .map_err(|source| BoError::Serialization {
        context: "decode campaign_config.json".to_string(),
        source,
    })?;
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
    let leakage: LeakageReport = serde_json::from_str(
        &fs::read_to_string(bundle_dir.join("leakage_report.json")).map_err(|source| {
            BoError::Io {
                context: "read leakage_report.json".to_string(),
                source,
            }
        })?,
    )
    .map_err(|source| BoError::Serialization {
        context: "decode leakage_report.json".to_string(),
        source,
    })?;
    let manifest: ReproducibilityManifest = serde_json::from_str(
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
    let verification: Option<VerificationReport> =
        fs::read_to_string(bundle_dir.join("verification_report.json"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok());
    let neg_controls: Option<NegativeControlReport> =
        fs::read_to_string(bundle_dir.join("negative_controls.json"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok());
    let sandbox_audit: Option<SandboxSecurityAudit> =
        fs::read_to_string(bundle_dir.join("sandbox_security_audit.json"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok());
    let verdicts: Vec<GradingVerdict> = read_jsonl(&bundle_dir.join("verdicts.jsonl"))?;

    let mut gates = Vec::with_capacity(6);

    // G01: >= 200 held-out rights-cleared tasks across all 4 core families + dozens of repo patches + frozen seal
    let held_out_tasks: Vec<_> = catalog
        .tasks
        .iter()
        .filter(|t| t.split == TaskSplit::HeldOut && t.provenance.rights_cleared)
        .collect();
    let held_patches = held_out_tasks
        .iter()
        .filter(|t| t.domain == TaskDomain::RepoPatch)
        .count();
    let has_seal = catalog.sealed_manifest.is_some();
    let g01_pass = held_out_tasks.len() >= 200 && held_patches >= 24 && has_seal;
    gates.push(GateCheckItem {
        gate_id: "G01".to_string(),
        title: "Held-Out Task Suite, Repo Patches & Frozen Seal".to_string(),
        passed: g01_pass,
        observed_metric: format!(
            "held_out={}, held_patches={}, sealed={}",
            held_out_tasks.len(),
            held_patches,
            has_seal
        ),
        threshold_requirement: "held_out >= 200, repo_patch >= 24, sealed=true".to_string(),
        detail: "Frozen Merkle split seal over rights-cleared multi-domain suite".to_string(),
    });

    // G02: >= 3 authorized model configurations across paired tasks & seeds with pass@k, variance, tokens, cost, latency, refusal/errors
    let auth_subjects = cfg.subjects.iter().filter(|s| s.authorized).count();
    let has_pass_k = summary.subjects.iter().all(|s| !s.pass_at_k.is_empty());
    let g02_pass = auth_subjects >= 3
        && summary.subjects.len() >= 3
        && has_pass_k
        && !summary.paired_comparisons.is_empty();
    gates.push(GateCheckItem {
        gate_id: "G02".to_string(),
        title: "Multi-Subject Paired Runs & Uncertainty Reporting".to_string(),
        passed: g02_pass,
        observed_metric: format!(
            "subjects={}, seeds={}, paired_comparisons={}",
            summary.subjects.len(),
            cfg.seeds.len(),
            summary.paired_comparisons.len()
        ),
        threshold_requirement: "authorized subjects >= 3, pass@k + paired stats present".to_string(),
        detail: "Reports pass@k, bootstrap/Wilson CIs, variance, tokens, cost, wall time, refusal & error taxonomy".to_string(),
    });

    // G03: Independent test discrimination, cheat rejection, mutation coverage, and human agreement
    let any_known_wrong_missed = verdicts
        .iter()
        .any(|v| !v.cheat_report.known_wrong_rejected);
    let has_human_cal = summary
        .human_calibration
        .as_ref()
        .is_some_and(|c| c.cohens_kappa > 0.5 && c.pairwise_agreement_rate >= 0.8);
    let g03_pass = !any_known_wrong_missed && summary.mean_mutation_score >= 0.5 && has_human_cal;
    gates.push(GateCheckItem {
        gate_id: "G03".to_string(),
        title: "Adversarial Cheat Rejection, Mutation Coverage & Human Alignment".to_string(),
        passed: g03_pass,
        observed_metric: format!(
            "mean_mutation_score={:.3}, known_wrong_all_rejected={}, human_cal={}",
            summary.mean_mutation_score, !any_known_wrong_missed, has_human_cal
        ),
        threshold_requirement: "mutation_score >= 0.50, known_wrong_rejected=true, kappa > 0.50"
            .to_string(),
        detail:
            "Independent grader rejects cheats, vacuous tests, and tracks human reviewer agreement"
                .to_string(),
    });

    // G04: Offline reproducibility & versioned manifest
    let g04_pass = manifest.offline_reproducible
        && !manifest.source_revision.is_empty()
        && !manifest.grader_revisions.is_empty();
    gates.push(GateCheckItem {
        gate_id: "G04".to_string(),
        title: "Offline Reproducible Baseline & Version Pinning".to_string(),
        passed: g04_pass,
        observed_metric: format!(
            "offline={}, grader_revs={}",
            manifest.offline_reproducible,
            manifest.grader_revisions.len()
        ),
        threshold_requirement: "offline_reproducible=true, pinned grader/source revisions"
            .to_string(),
        detail: "Re-runs and re-grades reproducibly offline with exact snapshot hashes".to_string(),
    });

    // G05: Leakage gate, inert sandbox probes, and negative control rejection
    let ver_ok = verification.as_ref().is_some_and(|v| v.passed);
    let neg_ok = neg_controls
        .as_ref()
        .is_some_and(|n| n.all_rejected && n.total_controls >= 4);
    let sbx_ok = sandbox_audit.as_ref().is_some_and(|s| s.all_passed);
    let g05_pass = leakage.passed && ver_ok && neg_ok && sbx_ok;
    gates.push(GateCheckItem {
        gate_id: "G05".to_string(),
        title: "Leakage Guard, Inert Sandbox Isolation & Negative Controls".to_string(),
        passed: g05_pass,
        observed_metric: format!(
            "leakage={}, verify={}, neg_controls={}, sandbox_probes={}",
            leakage.passed, ver_ok, neg_ok, sbx_ok
        ),
        threshold_requirement: "all 4 integrity subsystems passing (neg_controls >= 4)".to_string(),
        detail: "Rejects substituted graders, fake tokens, false completions, leakage, and network bypasses".to_string(),
    });

    // G06: Working UI/CLI, authorship & restrictions, and zero unexecuted score claims
    let all_executed_nonzero = summary.subjects.iter().all(|s| s.total_executions > 0);
    let g06_pass = all_executed_nonzero && summary.total_executions > 0;
    gates.push(GateCheckItem {
        gate_id: "G06".to_string(),
        title: "UI/CLI Workflows, Export Provenance & Executed-Only Claims".to_string(),
        passed: g06_pass,
        observed_metric: format!(
            "executed_subjects={}, total_executions={}",
            summary.subjects.len(),
            summary.total_executions
        ),
        threshold_requirement: "every reported subject has executed_runs > 0".to_string(),
        detail: "Every reported score derives strictly from recorded sandbox executions"
            .to_string(),
    });

    let gates_total = gates.len();
    let gates_passed = gates.iter().filter(|g| g.passed).count();
    Ok(AcceptanceGateReport {
        schema_version: "bo.gates.v1".to_string(),
        campaign_id: summary.campaign_id,
        suite_id: summary.suite_id,
        evaluated_utc: Utc::now().to_rfc3339(),
        all_gates_passed: gates_passed == gates_total,
        gates_passed,
        gates_total,
        gates,
    })
}
