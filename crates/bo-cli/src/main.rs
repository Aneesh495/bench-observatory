mod batch_cmd;
mod table_fmt;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use bo_domain::{
    AuthoringDraft, BoError, BoResult, CampaignConfig, ReceiptSigner, TypedErrorEnvelope,
    parse_campaign_config_json,
};
use bo_evidence::{
    audit_and_recover_bundle, build_diagnostics_bundle, build_portfolio_matrix,
    default_acceptance_config, diff_campaigns, evaluate_acceptance_gates,
    export_bundle_html_report, export_verdicts_csv, rejudge_campaign, replay_single_verdict,
    run_campaign, run_hard_patch_demonstration, run_semantic_negative_controls,
    verify_bundle_audit_chain, verify_evidence_bundle, verify_oracle_suite,
};
use bo_leakage::audit_suite_leakage;
use bo_sandbox::{export_task_oci_bundle, run_inert_security_probes};
use bo_server::serve_observatory;
use bo_stats::analyze_paired_power_and_fdr;
use bo_tasks::{TaskCatalog, atomic_write_json, bootstrap_observatory_suite};
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "bench-observatory",
    version,
    about = "Bench Observatory: reproducible LLM and coding-agent benchmark platform"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Generate and seal the 534-task rights-cleared benchmark suite
    Bootstrap {
        #[arg(long, default_value = "data/observatory-suite")]
        out_dir: PathBuf,
        #[arg(long, default_value = "observatory-v1")]
        suite_id: String,
    },
    /// Author and append a validated task bundle from a JSON draft file
    Author {
        #[arg(long)]
        suite: PathBuf,
        #[arg(long)]
        draft: PathBuf,
    },
    /// Seal a task suite cryptographically before observing evaluation results
    Seal {
        #[arg(long)]
        suite: PathBuf,
    },
    /// Execute a versioned campaign configuration or split run
    Run {
        #[arg(long)]
        suite: PathBuf,
        #[arg(long)]
        config: Option<PathBuf>,
        #[arg(long, default_value = "dev")]
        split: String,
        #[arg(long, default_value = "evidence/custom-run")]
        out_dir: PathBuf,
        #[arg(long, default_value = "local-dev")]
        source_revision: String,
        #[arg(long, default_value_t = false)]
        table: bool,
    },
    /// Run the required hard-patch portfolio demonstration and verify it
    Demo {
        #[arg(long, default_value = "data/observatory-suite")]
        suite: PathBuf,
        #[arg(long, default_value = "evidence/hard-patch-demo")]
        out_dir: PathBuf,
        #[arg(long, default_value = "local-dev")]
        source_revision: String,
    },
    /// Run the full 510 held-out task campaign across 4 authorized configurations and 3 seeds
    Acceptance {
        #[arg(long, default_value = "data/observatory-suite")]
        suite: PathBuf,
        #[arg(long, default_value = "evidence/acceptance")]
        out_dir: PathBuf,
        #[arg(long, default_value = "local-dev")]
        source_revision: String,
    },
    /// Independently verify an evidence bundle (hashes, signatures, stats, and decisive re-grading)
    Verify {
        #[arg(long)]
        bundle: PathBuf,
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Run 6 semantic negative controls against an evidence bundle
    NegControls {
        #[arg(long)]
        bundle: PathBuf,
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Re-run rubric scoring only on captured execution artifacts
    Rejudge {
        #[arg(long)]
        bundle: PathBuf,
        #[arg(long, default_value = "rubric-v2")]
        judge_id: String,
    },
    /// Replay and re-grade a single (task_id, subject_id, seed) snapshot in a fresh sandbox
    Replay {
        #[arg(long)]
        bundle: PathBuf,
        #[arg(long)]
        task_id: String,
        #[arg(long)]
        subject_id: String,
        #[arg(long)]
        seed: u64,
    },
    /// Audit a task suite for duplicates, near-duplicates, and held-out leakage
    LeakageAudit {
        #[arg(long)]
        suite: PathBuf,
        #[arg(long, default_value = "2026-06-01T00:00:00Z")]
        cutoff_utc: String,
    },
    /// Run inert sandbox budget, secret-scrubbing, and isolation security probes
    SandboxProbes,
    /// Export campaign comparison report with authorship and restrictions
    Export {
        #[arg(long)]
        bundle: PathBuf,
        #[arg(long)]
        out: PathBuf,
        #[arg(long, default_value = "json")]
        format: String,
    },
    /// Compare two campaign bundles task-by-task for fixes, regressions, and flakiness
    Diff {
        #[arg(long)]
        baseline: PathBuf,
        #[arg(long)]
        candidate: PathBuf,
    },
    /// Compute IRT difficulty/discrimination, Pareto frontier, and calibration diagnostics
    Diagnostics {
        #[arg(long)]
        bundle: PathBuf,
    },
    /// Ingest rights-cleared tasks from a JSONL file into a suite directory
    Ingest {
        #[arg(long)]
        suite: PathBuf,
        #[arg(long)]
        jsonl: PathBuf,
    },
    /// Execute every task's reference oracle solution inside an isolated sandbox
    VerifyOracle {
        #[arg(long, default_value = "data/observatory-suite")]
        suite: PathBuf,
    },
    /// Render a standalone portable HTML observability report for a campaign bundle
    HtmlReport {
        #[arg(long)]
        bundle: PathBuf,
        #[arg(long)]
        out: PathBuf,
    },
    /// Export an OCI Runtime Specification bundle (config.json + workspace) for a task
    OciExport {
        #[arg(long)]
        suite: PathBuf,
        #[arg(long)]
        task_id: String,
        #[arg(long)]
        out_dir: PathBuf,
    },
    /// Verify the tamper-evident hash-chained audit trail of a campaign bundle
    AuditChain {
        #[arg(long)]
        bundle: PathBuf,
    },
    /// Compute Benjamini-Hochberg FDR adjusted p-values and 80%-power MDE bounds
    PowerAnalysis {
        #[arg(long)]
        bundle: PathBuf,
    },
    /// Evaluate G01..G06 acceptance gates programmatically against an evidence bundle
    Gates {
        #[arg(long)]
        bundle: PathBuf,
        #[arg(long, default_value_t = false)]
        table: bool,
    },
    /// Audit and repair truncated JSONL tail lines or checkpoint drift in an evidence bundle
    Recover {
        #[arg(long)]
        bundle: PathBuf,
        #[arg(long, default_value_t = false)]
        apply: bool,
    },
    /// Summarize longitudinal pass rates and baseline uplift across all evidence campaigns
    PortfolioMatrix {
        #[arg(long, default_value = "evidence")]
        evidence_root: PathBuf,
        #[arg(long, default_value_t = false)]
        table: bool,
    },
    /// Classify every (subject, task) across repeated seeds into AlwaysPass/SeedFlaky/FalseCompletionTrap
    StabilityMatrix {
        #[arg(long)]
        bundle: PathBuf,
    },
    /// Compute random-effects ANOVA variance decomposition (between-task vs within-seed ICC)
    VarianceAnova {
        #[arg(long)]
        bundle: PathBuf,
    },
    /// Write or verify BUNDLE_SHA256SUMS.txt across top-level bundle artifacts
    BundleChecksums {
        #[arg(long)]
        bundle: PathBuf,
        #[arg(long, default_value_t = false)]
        verify: bool,
    },
    /// Scan dev vs held_out suites for exact normalized 5-gram containment overlap
    ContainmentScan {
        #[arg(long, default_value = "data/observatory-suite")]
        suite: PathBuf,
        #[arg(long, default_value_t = 0.65)]
        min_containment: f64,
    },
    /// Start the Observatory HTTP API and Web UI server
    Serve {
        #[arg(long, default_value = "data/observatory-suite")]
        suite: PathBuf,
        #[arg(long, default_value = "evidence")]
        evidence: PathBuf,
        #[arg(long, default_value = "web/dist")]
        web_dist: PathBuf,
        #[arg(long, default_value_t = 8792)]
        port: u16,
        #[arg(long, default_value = "local-dev")]
        source_revision: String,
    },
    /// Build, verify, and stage complete release acceptance evidence for a tagged release
    Release {
        #[arg(long)]
        tag: String,
        #[arg(long, default_value = "data/observatory-suite")]
        suite: PathBuf,
        #[arg(long, default_value = "dist_pkg/release")]
        out_dir: PathBuf,
        #[arg(long)]
        source_revision: String,
    },
}

#[tokio::main]
async fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let cli = Cli::parse();
    match dispatch(cli).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            let env = TypedErrorEnvelope::from(&err);
            eprintln!(
                "{}",
                serde_json::to_string_pretty(&env).unwrap_or_else(|_| err.to_string())
            );
            ExitCode::FAILURE
        }
    }
}

async fn dispatch(cli: Cli) -> BoResult<()> {
    let signer = ReceiptSigner::offline_reproducible_default();

    match cli.command {
        Commands::Bootstrap { out_dir, suite_id } => {
            let (catalog, manifest) = bootstrap_observatory_suite(suite_id, &signer)?;
            catalog.save_to_dir(&out_dir)?;
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({
                    "suite_id": catalog.suite_id,
                    "total_tasks": manifest.total_tasks,
                    "dev_tasks": manifest.dev_tasks,
                    "held_out_tasks": manifest.held_out_tasks,
                    "merkle_root": manifest.merkle_root,
                    "out_dir": out_dir,
                }))
                .unwrap_or_default()
            );
        }
        Commands::Author { suite, draft } => {
            let mut catalog = TaskCatalog::load_from_dir(&suite)?;
            let raw = fs::read_to_string(&draft).map_err(|source| BoError::Io {
                context: format!("read {}", draft.display()),
                source,
            })?;
            let parsed: AuthoringDraft =
                serde_json::from_str(&raw).map_err(|source| BoError::Serialization {
                    context: "decode AuthoringDraft".to_string(),
                    source,
                })?;
            let bundle = catalog.author_task(parsed)?;
            catalog.save_to_dir(&suite)?;
            println!(
                "{}",
                serde_json::to_string_pretty(&bundle).unwrap_or_default()
            );
        }
        Commands::Seal { suite } => {
            let mut catalog = TaskCatalog::load_from_dir(&suite)?;
            let manifest = catalog.seal_suite(&signer)?;
            catalog.save_to_dir(&suite)?;
            println!(
                "{}",
                serde_json::to_string_pretty(&manifest).unwrap_or_default()
            );
        }
        Commands::Run {
            suite,
            config,
            split,
            out_dir,
            source_revision,
            table,
        } => {
            let catalog = TaskCatalog::load_from_dir(&suite)?;
            let cfg: CampaignConfig = if let Some(cfg_path) = config {
                let raw = fs::read_to_string(&cfg_path).map_err(|source| BoError::Io {
                    context: format!("read {}", cfg_path.display()),
                    source,
                })?;
                parse_campaign_config_json(&raw)?
            } else {
                default_acceptance_config(&format!("campaign-{split}"), &catalog.suite_id, &split)
            };
            let (summary, manifest) =
                run_campaign(&catalog, &cfg, &out_dir, &source_revision, &signer)?;
            if table {
                println!("{}", table_fmt::format_campaign_table(&summary));
            } else {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&serde_json::json!({
                        "campaign_id": summary.campaign_id,
                        "total_executions": summary.total_executions,
                        "manifest_signature": manifest.signature_hex,
                    }))
                    .unwrap_or_default()
                );
            }
        }
        Commands::Demo {
            suite,
            out_dir,
            source_revision,
        } => {
            let catalog = TaskCatalog::load_from_dir(&suite)?;
            let demo = run_hard_patch_demonstration(&catalog, &out_dir, &source_revision, &signer)?;
            println!(
                "{}",
                serde_json::to_string_pretty(&demo).unwrap_or_default()
            );
        }
        Commands::Acceptance {
            suite,
            out_dir,
            source_revision,
        } => {
            let catalog = TaskCatalog::load_from_dir(&suite)?;
            let cfg =
                default_acceptance_config("acceptance-held-out-v1", &catalog.suite_id, "held_out");
            let (summary, manifest) =
                run_campaign(&catalog, &cfg, &out_dir, &source_revision, &signer)?;
            let verification = verify_evidence_bundle(&out_dir, &signer)?;
            atomic_write_json(&out_dir.join("verification_report.json"), &verification)?;
            let neg = run_semantic_negative_controls(&out_dir, &signer)?;
            atomic_write_json(&out_dir.join("negative_controls.json"), &neg)?;
            let probes = run_inert_security_probes()?;
            atomic_write_json(&out_dir.join("sandbox_security_audit.json"), &probes)?;
            if !verification.passed || !neg.all_rejected || !probes.all_passed {
                return Err(BoError::VerificationFailed {
                    check: "acceptance_campaign".to_string(),
                    detail: format!(
                        "verify={}, neg_all_rejected={}, probes={}",
                        verification.passed, neg.all_rejected, probes.all_passed
                    ),
                });
            }
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({
                    "campaign_id": summary.campaign_id,
                    "total_tasks": summary.total_tasks,
                    "total_executions": summary.total_executions,
                    "verification_passed": verification.passed,
                    "negative_controls_rejected": format!("{}/{}", neg.rejected_count, neg.total_controls),
                    "sandbox_probes_passed": probes.all_passed,
                    "manifest_signature": manifest.signature_hex,
                }))
                .unwrap_or_default()
            );
        }
        Commands::Verify { bundle, out } => {
            let report = verify_evidence_bundle(&bundle, &signer)?;
            if let Some(out_path) = out {
                atomic_write_json(&out_path, &report)?;
            }
            println!(
                "{}",
                serde_json::to_string_pretty(&report).unwrap_or_default()
            );
            if !report.passed {
                return Err(BoError::VerificationFailed {
                    check: "verify_evidence_bundle".to_string(),
                    detail: format!("{} checks failed", report.checks_failed),
                });
            }
        }
        Commands::NegControls { bundle, out } => {
            let report = run_semantic_negative_controls(&bundle, &signer)?;
            if let Some(out_path) = out {
                atomic_write_json(&out_path, &report)?;
            }
            println!(
                "{}",
                serde_json::to_string_pretty(&report).unwrap_or_default()
            );
            if !report.all_rejected {
                return Err(BoError::VerificationFailed {
                    check: "neg_controls".to_string(),
                    detail: format!(
                        "only {}/{} negative controls rejected",
                        report.rejected_count, report.total_controls
                    ),
                });
            }
        }
        Commands::Rejudge { bundle, judge_id } => {
            let summary = rejudge_campaign(&bundle, &judge_id, &signer)?;
            println!(
                "{}",
                serde_json::to_string_pretty(&summary).unwrap_or_default()
            );
        }
        Commands::Replay {
            bundle,
            task_id,
            subject_id,
            seed,
        } => {
            let verdict = replay_single_verdict(&bundle, &task_id, &subject_id, seed, &signer)?;
            println!(
                "{}",
                serde_json::to_string_pretty(&verdict).unwrap_or_default()
            );
        }
        Commands::LeakageAudit { suite, cutoff_utc } => {
            let catalog = TaskCatalog::load_from_dir(&suite)?;
            let report = audit_suite_leakage(&catalog.suite_id, &catalog.tasks, &[], &cutoff_utc)?;
            println!(
                "{}",
                serde_json::to_string_pretty(&report).unwrap_or_default()
            );
            if !report.passed {
                return Err(BoError::LeakageViolation {
                    rule: "suite_leakage_audit".to_string(),
                    detail: format!("{} findings triggered", report.findings.len()),
                });
            }
        }
        Commands::SandboxProbes => {
            let audit = run_inert_security_probes()?;
            println!(
                "{}",
                serde_json::to_string_pretty(&audit).unwrap_or_default()
            );
            if !audit.all_passed {
                return Err(BoError::SandboxPolicy {
                    category: bo_domain::ErrorCategory::PolicyViolation,
                    detail: "one or more sandbox security probes failed".to_string(),
                });
            }
        }
        Commands::Export {
            bundle,
            out,
            format,
        } => {
            if format == "csv" {
                let csv = export_verdicts_csv(&bundle)?;
                fs::write(&out, csv).map_err(|source| BoError::Io {
                    context: format!("write {}", out.display()),
                    source,
                })?;
                println!("Exported CSV verdicts to {}", out.display());
            } else {
                let summary: bo_domain::CampaignSummary = serde_json::from_str(
                    &fs::read_to_string(bundle.join("summary.json")).map_err(|source| {
                        BoError::Io {
                            context: "read summary.json".to_string(),
                            source,
                        }
                    })?,
                )
                .map_err(|source| BoError::Serialization {
                    context: "decode summary.json".to_string(),
                    source,
                })?;
                let payload = serde_json::json!({
                    "exported_utc": chrono::Utc::now().to_rfc3339(),
                    "authorship": "Bench Observatory (Aneesh Krishna)",
                    "license": "MIT",
                    "restrictions": [
                        "Held-out prompts and hidden tests remain sealed.",
                        "Scores reflect executed configurations only."
                    ],
                    "summary": summary,
                });
                atomic_write_json(&out, &payload)?;
                println!("Exported comparison report to {}", out.display());
            }
        }
        Commands::Diff {
            baseline,
            candidate,
        } => {
            let report = diff_campaigns(&baseline, &candidate)?;
            println!(
                "{}",
                serde_json::to_string_pretty(&report).unwrap_or_default()
            );
        }
        Commands::Diagnostics { bundle } => {
            let diag = build_diagnostics_bundle(&bundle)?;
            println!(
                "{}",
                serde_json::to_string_pretty(&diag).unwrap_or_default()
            );
        }
        Commands::Ingest { suite, jsonl } => {
            let mut catalog = TaskCatalog::load_from_dir(&suite)?;
            let content = fs::read_to_string(&jsonl).map_err(|source| BoError::Io {
                context: format!("read {}", jsonl.display()),
                source,
            })?;
            let count = catalog.ingest_jsonl(&content)?;
            catalog.save_to_dir(&suite)?;
            println!("Ingested {count} tasks into {}", suite.display());
        }
        Commands::VerifyOracle { suite } => {
            let catalog = TaskCatalog::load_from_dir(&suite)?;
            let report = verify_oracle_suite(&catalog, &signer)?;
            println!(
                "{}",
                serde_json::to_string_pretty(&report).unwrap_or_default()
            );
            if !report.all_passed {
                return Err(BoError::VerificationFailed {
                    check: "verify_oracle_suite".to_string(),
                    detail: format!(
                        "{} oracle tasks failed: {:?}",
                        report.failed_task_ids.len(),
                        report.failed_task_ids
                    ),
                });
            }
        }
        Commands::HtmlReport { bundle, out } => {
            export_bundle_html_report(&bundle, &out)?;
            println!("Wrote standalone HTML report to {}", out.display());
        }
        Commands::OciExport {
            suite,
            task_id,
            out_dir,
        } => {
            let catalog = TaskCatalog::load_from_dir(&suite)?;
            let task = catalog
                .tasks
                .iter()
                .find(|t| t.task_id == task_id)
                .ok_or_else(|| BoError::NotFound {
                    kind: "task".to_string(),
                    id: task_id,
                })?;
            let exp = export_task_oci_bundle(task, &out_dir)?;
            println!("{}", serde_json::to_string_pretty(&exp).unwrap_or_default());
        }
        Commands::AuditChain { bundle } => {
            let count = verify_bundle_audit_chain(&bundle, &signer)?;
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({
                    "bundle": bundle,
                    "audit_entries_verified": count,
                    "chain_valid": true
                }))
                .unwrap_or_default()
            );
        }
        Commands::PowerAnalysis { bundle } => {
            let summary: bo_domain::CampaignSummary = serde_json::from_str(
                &fs::read_to_string(bundle.join("summary.json")).map_err(|source| BoError::Io {
                    context: "read summary.json".to_string(),
                    source,
                })?,
            )
            .map_err(|source| BoError::Serialization {
                context: "decode summary.json".to_string(),
                source,
            })?;
            let rep = analyze_paired_power_and_fdr(&summary.paired_comparisons);
            println!("{}", serde_json::to_string_pretty(&rep).unwrap_or_default());
        }
        Commands::Gates { bundle, table } => {
            let rep = evaluate_acceptance_gates(&bundle)?;
            if table {
                println!("{}", table_fmt::format_gates_table(&rep));
            } else {
                println!("{}", serde_json::to_string_pretty(&rep).unwrap_or_default());
            }
            if !rep.all_gates_passed {
                return Err(BoError::VerificationFailed {
                    check: "acceptance_gates".to_string(),
                    detail: format!("{}/{} gates passed", rep.gates_passed, rep.gates_total),
                });
            }
        }
        Commands::Recover { bundle, apply } => {
            let rep = audit_and_recover_bundle(&bundle, apply)?;
            println!("{}", serde_json::to_string_pretty(&rep).unwrap_or_default());
        }
        Commands::PortfolioMatrix {
            evidence_root,
            table,
        } => {
            let rep = build_portfolio_matrix(&evidence_root)?;
            if table {
                println!("{}", table_fmt::format_portfolio_matrix_table(&rep));
            } else {
                println!("{}", serde_json::to_string_pretty(&rep).unwrap_or_default());
            }
        }
        Commands::StabilityMatrix { bundle } => {
            batch_cmd::run_stability_matrix_cmd(&bundle)?;
        }
        Commands::VarianceAnova { bundle } => {
            batch_cmd::run_variance_anova_cmd(&bundle)?;
        }
        Commands::BundleChecksums { bundle, verify } => {
            batch_cmd::run_bundle_checksums_cmd(&bundle, verify)?;
        }
        Commands::ContainmentScan {
            suite,
            min_containment,
        } => {
            batch_cmd::run_containment_scan_cmd(&suite, min_containment)?;
        }
        Commands::Serve {
            suite,
            evidence,
            web_dist,
            port,
            source_revision,
        } => {
            let dist_opt = if web_dist.exists() {
                Some(web_dist)
            } else {
                None
            };
            serve_observatory(suite, evidence, dist_opt, port, source_revision).await?;
        }
        Commands::Release {
            tag,
            suite,
            out_dir,
            source_revision,
        } => {
            run_release_stage(&tag, &suite, &out_dir, &source_revision, &signer)?;
        }
    }
    Ok(())
}

fn run_release_stage(
    tag: &str,
    suite_dir: &Path,
    out_dir: &Path,
    source_revision: &str,
    signer: &ReceiptSigner,
) -> BoResult<()> {
    let catalog = TaskCatalog::load_from_dir(suite_dir)?;
    let ev_dir = out_dir.join("evidence");
    let demo_dir = ev_dir.join("demo");
    fs::create_dir_all(&ev_dir).map_err(|source| BoError::Io {
        context: format!("create_dir_all {}", ev_dir.display()),
        source,
    })?;

    let cfg = default_acceptance_config("acceptance-held-out-v1", &catalog.suite_id, "held_out");
    let (summary, _manifest) = run_campaign(&catalog, &cfg, &ev_dir, source_revision, signer)?;
    let ver = verify_evidence_bundle(&ev_dir, signer)?;
    atomic_write_json(&ev_dir.join("verification_report.json"), &ver)?;
    let neg = run_semantic_negative_controls(&ev_dir, signer)?;
    atomic_write_json(&ev_dir.join("negative_controls.json"), &neg)?;
    let probes = run_inert_security_probes()?;
    atomic_write_json(&ev_dir.join("sandbox_security_audit.json"), &probes)?;

    let demo = run_hard_patch_demonstration(&catalog, &demo_dir, source_revision, signer)?;
    atomic_write_json(
        &ev_dir.join("demo_verification_report.json"),
        &demo.verification,
    )?;

    if !ver.passed || !neg.all_rejected || !probes.all_passed || !demo.verification.passed {
        return Err(BoError::VerificationFailed {
            check: "release_gates".to_string(),
            detail: "one or more release verification gates failed".to_string(),
        });
    }

    let release_md = format!(
        "# Bench Observatory Release Evidence ({tag})\n\n\
        - Source revision: `{source_revision}`\n\
        - Suite ID: `{}` (Merkle root `{}`)\n\
        - Held-out tasks evaluated: {}\n\
        - Total campaign executions: {}\n\
        - Independent bundle verification: `{}` ({}/{} checks passed)\n\
        - Semantic negative controls rejected: {}/{}\n\
        - Sandbox inert security probes: `{}`\n\
        - Hard-patch demonstration (`{}`): verified `{}`\n",
        catalog.suite_id,
        catalog
            .sealed_manifest
            .as_ref()
            .map(|m| m.merkle_root.as_str())
            .unwrap_or("unsealed"),
        summary.total_tasks,
        summary.total_executions,
        ver.passed,
        ver.checks_run - ver.checks_failed,
        ver.checks_run,
        neg.rejected_count,
        neg.total_controls,
        probes.all_passed,
        demo.task_id,
        demo.verification.passed
    );
    fs::write(out_dir.join("RELEASE_EVIDENCE.md"), release_md).map_err(|source| BoError::Io {
        context: "write RELEASE_EVIDENCE.md".to_string(),
        source,
    })?;
    println!(
        "Staged verified release evidence for {tag} at {}",
        out_dir.display()
    );
    Ok(())
}
