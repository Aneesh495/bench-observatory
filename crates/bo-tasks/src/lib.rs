pub mod catalog;
pub mod code_compiler_gen;
pub mod code_concurrency_gen;
pub mod code_extra_gen;
pub mod code_gen;
pub mod code_network_gen;
pub mod code_storage_gen;
pub mod code_systems_gen;
pub mod importers;
pub mod long_context_audit_gen;
pub mod long_context_code_gen;
pub mod long_context_extra_gen;
pub mod long_context_gen;
pub mod long_context_ir_gen;
pub mod patch_extra_gen;
pub mod patch_gen;
pub mod patch_network_gen;
pub mod patch_state_gen;
pub mod patch_storage_gen;
pub mod patch_systems_gen;
pub mod patch_txn_gen;
pub mod retrieval_advisory_gen;
pub mod retrieval_extra_gen;
pub mod retrieval_gen;
pub mod retrieval_policy_gen;
pub mod rust_bash_gen;
pub mod structured_extra_gen;
pub mod structured_gen;
pub mod structured_openapi_gen;
pub mod structured_policy_gen;
pub mod structured_sarif_gen;

use bo_domain::{BoResult, ReceiptSigner, SealedSuiteManifest};
pub use catalog::{TaskCatalog, atomic_write_json};
pub use importers::{ExternalTaskRow, convert_external_row};

/// Builds the full rights-cleared Bench Observatory suite containing 266 tasks
/// (24 dev + 242 held_out) across all 5 capability domains and 4 runtimes, and seals it
/// cryptographically prior to running any benchmark evaluations.
pub fn bootstrap_observatory_suite(
    suite_id: impl Into<String>,
    signer: &ReceiptSigner,
) -> BoResult<(TaskCatalog, SealedSuiteManifest)> {
    let mut tasks = Vec::with_capacity(902);
    tasks.extend(code_gen::generate_code_creation_tasks());
    tasks.extend(code_extra_gen::generate_extra_code_tasks());
    tasks.extend(code_systems_gen::generate_systems_code_tasks());
    tasks.extend(code_concurrency_gen::generate_concurrency_code_tasks());
    tasks.extend(code_compiler_gen::generate_compiler_code_tasks());
    tasks.extend(code_network_gen::generate_network_code_tasks());
    tasks.extend(code_storage_gen::generate_storage_code_tasks());
    tasks.extend(rust_bash_gen::generate_rust_and_bash_tasks());
    tasks.extend(patch_gen::generate_repo_patch_tasks());
    tasks.extend(patch_extra_gen::generate_extra_repo_patch_tasks());
    tasks.extend(patch_systems_gen::generate_systems_patch_tasks());
    tasks.extend(patch_txn_gen::generate_txn_patch_tasks());
    tasks.extend(patch_state_gen::generate_state_patch_tasks());
    tasks.extend(patch_network_gen::generate_network_patch_tasks());
    tasks.extend(patch_storage_gen::generate_storage_patch_tasks());
    tasks.extend(structured_gen::generate_structured_output_tasks());
    tasks.extend(structured_extra_gen::generate_extra_structured_tasks());
    tasks.extend(structured_openapi_gen::generate_openapi_structured_tasks());
    tasks.extend(structured_sarif_gen::generate_sarif_structured_tasks());
    tasks.extend(structured_policy_gen::generate_iam_policy_structured_tasks());
    tasks.extend(retrieval_gen::generate_source_retrieval_tasks());
    tasks.extend(retrieval_extra_gen::generate_extra_retrieval_tasks());
    tasks.extend(retrieval_advisory_gen::generate_advisory_retrieval_tasks());
    tasks.extend(retrieval_policy_gen::generate_sla_retrieval_tasks());
    tasks.extend(long_context_gen::generate_long_context_tasks());
    tasks.extend(long_context_extra_gen::generate_extra_long_context_tasks());
    tasks.extend(long_context_code_gen::generate_codebase_long_context_tasks());
    tasks.extend(long_context_ir_gen::generate_ir_long_context_tasks());
    tasks.extend(long_context_audit_gen::generate_syscall_audit_long_context_tasks());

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
        let (catalog, manifest) = bootstrap_observatory_suite("observatory-v1", &signer).unwrap();
        assert_eq!(catalog.tasks.len(), 902);
        assert_eq!(manifest.held_out_tasks, 878);
        assert_eq!(manifest.dev_tasks, 24);
        assert!(manifest.held_out_tasks >= 200);

        let patch_held = catalog
            .tasks
            .iter()
            .filter(|t| t.domain == TaskDomain::RepoPatch && t.split == TaskSplit::HeldOut)
            .count();
        assert_eq!(patch_held, 246);

        catalog.verify_sealed_manifest(&signer).unwrap();
    }
}
