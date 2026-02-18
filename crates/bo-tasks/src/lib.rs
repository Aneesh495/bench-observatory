pub mod catalog;
pub mod code_gen;
pub mod long_context_gen;
pub mod patch_gen;
pub mod retrieval_gen;
pub mod structured_gen;

use bo_domain::{BoResult, ReceiptSigner, SealedSuiteManifest};
pub use catalog::{TaskCatalog, atomic_write_json};

/// Builds the full rights-cleared Bench Observatory suite containing 242 tasks
/// (22 dev + 220 held_out) across all 5 capability domains and seals it
/// cryptographically prior to running any benchmark evaluations.
pub fn bootstrap_observatory_suite(
    suite_id: impl Into<String>,
    signer: &ReceiptSigner,
) -> BoResult<(TaskCatalog, SealedSuiteManifest)> {
    let mut tasks = Vec::with_capacity(242);
    tasks.extend(code_gen::generate_code_creation_tasks());
    tasks.extend(patch_gen::generate_repo_patch_tasks());
    tasks.extend(structured_gen::generate_structured_output_tasks());
    tasks.extend(retrieval_gen::generate_source_retrieval_tasks());
    tasks.extend(long_context_gen::generate_long_context_tasks());

    let mut catalog = TaskCatalog::new(suite_id, tasks)?;
    let manifest = catalog.seal_suite(signer)?;
    Ok((catalog, manifest))
}

#[cfg(test)]
mod tests {
    use super::*;
    use bo_domain::{TaskDomain, TaskSplit};

    #[test]
    fn bootstrap_produces_over_200_held_out_tasks_and_valid_seal() {
        let signer = ReceiptSigner::offline_reproducible_default();
        let (catalog, manifest) =
            bootstrap_observatory_suite("observatory-v1", &signer).unwrap();
        assert_eq!(catalog.tasks.len(), 242);
        assert_eq!(manifest.held_out_tasks, 220);
        assert_eq!(manifest.dev_tasks, 22);
        assert!(manifest.held_out_tasks >= 200);

        let patch_held = catalog
            .tasks
            .iter()
            .filter(|t| t.domain == TaskDomain::RepoPatch && t.split == TaskSplit::HeldOut)
            .count();
        assert_eq!(patch_held, 50);

        catalog.verify_sealed_manifest(&signer).unwrap();
    }
}
