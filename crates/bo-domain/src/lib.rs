pub mod audit_log;
pub mod capability_tag;
pub mod config;
pub mod error;
pub mod evidence;
pub mod execution;
pub mod grading;
pub mod hashing;
pub mod provenance;
pub mod report_schema;
pub mod split_policy;
pub mod task;

pub use audit_log::{AuditChain, AuditChainEntry};
pub use capability_tag::{SuiteTagSummary, normalize_capability_tag, summarize_suite_tags};
pub use config::{
    BackendKind, CampaignConfig, ConfigVersion, ModelSubjectConfig, PricingSchedule,
    ResourcePolicy, StorageBudget, parse_campaign_config_json,
};
pub use error::{BoError, BoResult, ErrorCategory, TypedErrorEnvelope};
pub use evidence::{
    CampaignSummary, ConfidenceInterval, HardPatchDemoResult, LeakageFinding, LeakageReport,
    NegativeControlCaseResult, NegativeControlReport, PairedComparison, PassAtKEstimate,
    ReproducibilityManifest, SubjectSummary, VerificationCheck, VerificationReport,
};
pub use execution::{
    CandidateSubmission, ExecutionRecord, FinishReason, RefusalClass, SamplingReceipt,
    SandboxOutcome, ToolCallRecord, ToolKind,
};
pub use grading::{
    CheatDetectionReport, GradingTrack, GradingVerdict, HumanReviewCalibration, MutationReport,
    RejudgeRequest, ReplayRequest, RubricScore, TrackScores, VerdictStatus,
};
pub use hashing::{
    ReceiptSigner, canonical_json_string, canonical_sha256, canonicalize_json_value,
    merkle_root_hex, sha256_bytes, sha256_str,
};
pub use provenance::{
    MerkleInclusionProof, MerkleProofStep, build_merkle_inclusion_proof,
    verify_merkle_inclusion_proof,
};
pub use report_schema::{AcceptanceGateReport, GateCheckItem};
pub use split_policy::{SuiteFreezePolicy, validate_suite_freeze_policy};
pub use task::{
    AdversarialCase, AuthoringDraft, DisplayedInput, HiddenSpec, OracleSpec, PassDefinition,
    PublicTaskView, RepoFile, SealedSuiteManifest, SealedTaskRecord, SourceDocument, TaskBundle,
    TaskDomain, TaskHashes, TaskLanguage, TaskProvenance, TaskSplit, validate_relative_repo_path,
};

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn canonical_hash_is_order_independent_for_json_keys() {
        let a = serde_json::json!({"b": 2, "a": {"z": 9, "y": 8}});
        let b = serde_json::json!({"a": {"y": 8, "z": 9}, "b": 2});
        assert_eq!(canonical_sha256(&a).unwrap(), canonical_sha256(&b).unwrap());
    }

    #[test]
    fn signer_roundtrip_and_tamper_rejection() {
        let signer = ReceiptSigner::offline_reproducible_default();
        let payload = serde_json::json!({"task_id": "t1", "passed": true});
        let sig = signer.sign_canonical(&payload).unwrap();
        assert!(signer.verify_canonical(&payload, &sig).unwrap());

        let tampered = serde_json::json!({"task_id": "t1", "passed": false});
        assert!(!signer.verify_canonical(&tampered, &sig).unwrap());
    }

    #[test]
    fn config_rejects_incompatible_version_and_unauthorized_subject() {
        let bad_ver = r#"{"schema_version": "bo.config.v99"}"#;
        let err = parse_campaign_config_json(bad_ver).unwrap_err();
        assert_eq!(err.code(), "E_CONFIG_VERSION");

        let cfg = CampaignConfig {
            schema_version: ConfigVersion::V1,
            campaign_id: "c1".into(),
            suite_id: "s1".into(),
            split: "held_out".into(),
            seeds: vec![11],
            pass_k_values: vec![1],
            subjects: vec![ModelSubjectConfig {
                subject_id: "unauth".into(),
                display_name: "Unauth".into(),
                model_version: "1".into(),
                backend: BackendKind::LocalSynthFast,
                endpoint_url: None,
                api_key_env: None,
                cli_command: None,
                temperature: 0.2,
                top_p: 0.95,
                max_tokens: 1024,
                max_tool_steps: 4,
                authorized: false,
                pricing: None,
                extra_params: BTreeMap::new(),
            }],
            default_resource_policy: ResourcePolicy::default(),
            storage_budget: StorageBudget::default(),
            contamination_cutoff_utc: "2026-06-01T00:00:00Z".into(),
            enable_mutation_testing: true,
            enable_rubric_judge: true,
            max_total_wall_secs: 300,
            offline_mode: true,
        };
        assert_eq!(cfg.validate().unwrap_err().code(), "E_VALIDATION");
    }

    #[test]
    fn task_bundle_rejects_traversal_and_hash_tampering() {
        let mut bundle = TaskBundle {
            schema_version: "bo.task.v1".into(),
            task_id: "demo-1".into(),
            domain: TaskDomain::CodeCreation,
            language: TaskLanguage::Python,
            split: TaskSplit::Dev,
            grader_revision: "grader-v1".into(),
            pass_definition: PassDefinition::AllHiddenTestsPass,
            resource_policy: ResourcePolicy::default(),
            displayed_input: DisplayedInput {
                title: "Add".into(),
                prompt: "Return a+b".into(),
                starter_files: vec![RepoFile {
                    path: "src/sol.py".into(),
                    content: "def add(a,b): pass\n".into(),
                    read_only: false,
                }],
                visible_tests: vec![],
                source_documents: vec![],
                output_schema: None,
                allowed_tools: vec!["read_file".into()],
                expects_refusal: false,
            },
            hidden_spec: HiddenSpec {
                hidden_test_files: vec![RepoFile {
                    path: "tests/test_hidden.py".into(),
                    content: "assert True\n".into(),
                    read_only: true,
                }],
                test_command: vec!["python3".into(), "tests/test_hidden.py".into()],
                expected_json: None,
                required_fact_tokens: vec![],
                required_citations: vec![],
                forbidden_output_patterns: vec![],
                snapshot_expected_stdout: None,
                mutation_targets: vec!["src/sol.py".into()],
                adversarial_cases: vec![],
            },
            oracle_spec: OracleSpec {
                solution_files: vec![RepoFile {
                    path: "src/sol.py".into(),
                    content: "def add(a,b): return a+b\n".into(),
                    read_only: false,
                }],
                unified_patch: None,
                text_response: None,
                rationale: "direct sum".into(),
            },
            provenance: TaskProvenance {
                author: "bench-observatory".into(),
                license: "MIT".into(),
                created_utc: "2026-05-01T00:00:00Z".into(),
                source_kind: "synthetic".into(),
                rights_cleared: true,
                paired_group_id: Some("grp-1".into()),
                restrictions: vec![],
            },
            tags: vec!["math".into()],
            hashes: TaskHashes {
                input_hash: String::new(),
                hidden_hash: String::new(),
                oracle_hash: String::new(),
                grader_hash: String::new(),
                bundle_hash: String::new(),
            },
        };
        bundle.finalize_hashes().unwrap();
        assert!(bundle.validate().is_ok());

        bundle.hidden_spec.test_command.push("--tamper".into());
        assert_eq!(bundle.validate().unwrap_err().code(), "E_SEALED_IMMUTABLE");
    }

    #[test]
    fn audit_chain_detects_tampering_at_any_link() {
        let signer = ReceiptSigner::offline_reproducible_default();
        let mut chain = AuditChain::new();
        chain
            .append("suite_seal", "cli", "obs-v1", "sealed 242 tasks", &signer)
            .unwrap();
        chain
            .append(
                "campaign_run",
                "cli",
                "camp-1",
                "finished 660 runs",
                &signer,
            )
            .unwrap();
        chain.verify(&signer).unwrap();

        chain.entries[0].detail = "tampered".into();
        assert!(chain.verify(&signer).is_err());
    }
}
