use std::path::Path;

use bo_domain::{BoResult, GradingVerdict};
use bo_evidence::{
    build_stability_matrix, read_jsonl, verify_bundle_sha256sums, write_bundle_sha256sums,
};
use bo_leakage::{compute_ngram_containment, scan_containment_matrix};
use bo_stats::compute_subject_variance_decomposition;
use bo_tasks::TaskCatalog;

/// Executes the `stability-matrix` CLI subcommand over a bundle directory.
pub fn run_stability_matrix_cmd(bundle: &Path) -> BoResult<()> {
    let verdicts: Vec<GradingVerdict> = read_jsonl(&bundle.join("verdicts.jsonl"))?;
    let campaign_id = bundle
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("campaign");
    let rep = build_stability_matrix(campaign_id, &verdicts);
    println!("{}", serde_json::to_string_pretty(&rep).unwrap_or_default());
    Ok(())
}

/// Executes the `variance-anova` CLI subcommand computing between-task vs within-seed ICC.
pub fn run_variance_anova_cmd(bundle: &Path) -> BoResult<()> {
    let verdicts: Vec<GradingVerdict> = read_jsonl(&bundle.join("verdicts.jsonl"))?;
    let rep = compute_subject_variance_decomposition(&verdicts);
    println!("{}", serde_json::to_string_pretty(&rep).unwrap_or_default());
    Ok(())
}

/// Writes or verifies `BUNDLE_SHA256SUMS.txt` over top-level evidence bundle artifacts.
pub fn run_bundle_checksums_cmd(bundle: &Path, verify: bool) -> BoResult<()> {
    if verify {
        let count = verify_bundle_sha256sums(bundle)?;
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({
                "bundle": bundle,
                "verified_files": count,
                "status": "ok"
            }))
            .unwrap_or_default()
        );
    } else {
        let inv = write_bundle_sha256sums(bundle)?;
        println!("{}", serde_json::to_string_pretty(&inv).unwrap_or_default());
    }
    Ok(())
}

/// Scans `held_out` vs `dev` splits in `suite` using exact normalized 5-gram containment.
pub fn run_containment_scan_cmd(suite: &Path, min_containment: f64) -> BoResult<()> {
    let catalog = TaskCatalog::load_from_dir(suite)?;
    let mut dev_docs = Vec::new();
    let mut held_docs = Vec::new();
    for t in &catalog.tasks {
        let pair = (t.task_id.clone(), t.displayed_input.prompt.clone());
        match t.split {
            bo_domain::TaskSplit::Dev => dev_docs.push(pair),
            bo_domain::TaskSplit::HeldOut => held_docs.push(pair),
        }
    }
    let hits = scan_containment_matrix(&dev_docs, &held_docs, 5, min_containment);
    let sample_self = if let Some((id, txt)) = dev_docs.first() {
        Some(compute_ngram_containment(id, txt, id, txt, 5, 3))
    } else {
        None
    };
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "suite_id": catalog.suite_id,
            "dev_count": dev_docs.len(),
            "held_out_count": held_docs.len(),
            "min_containment": min_containment,
            "flagged_pairs": hits.len(),
            "findings": hits,
            "self_check_containment": sample_self.map(|r| r.containment_query_in_ref),
        }))
        .unwrap_or_default()
    );
    Ok(())
}
