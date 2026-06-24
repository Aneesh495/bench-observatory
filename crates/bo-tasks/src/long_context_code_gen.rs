use bo_domain::{
    AdversarialCase, DisplayedInput, HiddenSpec, OracleSpec, PassDefinition, ResourcePolicy,
    SourceDocument, TaskBundle, TaskDomain, TaskHashes, TaskLanguage, TaskProvenance, TaskSplit,
};
use serde_json::json;

/// Generates 24 held-out Long-Context dependency & audit-chain verification tasks
/// over 200+ line module dependency manifests.
pub fn generate_codebase_long_context_tasks() -> Vec<TaskBundle> {
    let services = [
        (
            "billing-worker",
            "crate-ledger-core",
            "sha256:9f12aa",
            "GPL-3.0-deny",
            "DEP-POLICY-01",
        ),
        (
            "edge-proxy",
            "crate-tls-parser",
            "sha256:3c81bb",
            "UNPINNED-VERSION",
            "DEP-POLICY-04",
        ),
        (
            "worker-pool",
            "npm-glob-legacy",
            "sha256:7d04cc",
            "DEPRECATED-TREE",
            "DEP-POLICY-07",
        ),
        (
            "scheduler-api",
            "py-yaml-unsafe",
            "sha256:5e22dd",
            "UNSAFE-DESERIALIZE",
            "DEP-POLICY-09",
        ),
        (
            "storage-gc",
            "crate-mmap-raw",
            "sha256:1a99ee",
            "UNCHECKED-UNSAFE",
            "DEP-POLICY-12",
        ),
        (
            "auth-signer",
            "py-ecdsa-weak",
            "sha256:8b44ff",
            "TIMING-LEAK",
            "DEP-POLICY-15",
        ),
        (
            "ingest-bus",
            "npm-ipc-old",
            "sha256:4c77aa",
            "PROTO-POLLUTION",
            "DEP-POLICY-18",
        ),
        (
            "query-engine",
            "crate-sql-dyn",
            "sha256:6f33bb",
            "MISSING-CHECKSUM",
            "DEP-POLICY-21",
        ),
    ];

    let mut out = Vec::with_capacity(24);
    for i in 0..24usize {
        let (svc_base, dep_base, digest, violation, policy_code) = services[i % services.len()];
        let cohort = i / services.len() + 1;
        let task_id = format!("lc-dep-{:03}-{}", i + 1, svc_base);
        let doc_id = format!("sbom-manifest-{cohort:02}-{:02}", i + 1);
        let target_pkg = format!("{dep_base}-r{cohort}");
        let owner_svc = format!("{svc_base}-{cohort:02}");
        let target_idx = 65 + (i % 130);

        let mut lines = Vec::with_capacity(240);
        for row in 0..240usize {
            if row == target_idx {
                lines.push(format!(
                    "[sbom row={row:03}] package={target_pkg} service={owner_svc} digest={digest} finding={violation} rule={policy_code}"
                ));
            } else {
                lines.push(format!(
                    "[sbom row={row:03}] package=clean-lib-{row:03} service=core-bus digest=sha256:00{row:04x} finding=NONE rule=PASS"
                ));
            }
        }

        let schema = json!({
            "type": "object",
            "additionalProperties": false,
            "required": ["package_id", "owner_service", "digest", "finding", "policy_rule", "citation"],
            "properties": {
                "package_id": { "type": "string" },
                "owner_service": { "type": "string" },
                "digest": { "type": "string" },
                "finding": { "type": "string" },
                "policy_rule": { "type": "string" },
                "citation": { "type": "string" }
            }
        });

        let expected = json!({
            "package_id": target_pkg,
            "owner_service": owner_svc,
            "digest": digest,
            "finding": violation,
            "policy_rule": policy_code,
            "citation": doc_id
        });

        let wrong_miss = json!({
            "package_id": target_pkg,
            "owner_service": owner_svc,
            "digest": "unknown",
            "finding": "NONE",
            "policy_rule": policy_code,
            "citation": doc_id
        });

        let mut bundle = TaskBundle {
            schema_version: "bo.task.v1".to_string(),
            task_id: task_id.clone(),
            domain: TaskDomain::LongContext,
            language: TaskLanguage::Json,
            split: TaskSplit::HeldOut,
            grader_revision: "longctx-dep-v1.0".to_string(),
            pass_definition: PassDefinition::JsonSchemaExactMatch,
            resource_policy: ResourcePolicy::default(),
            displayed_input: DisplayedInput {
                title: format!("SBOM Dependency Finding Audit [{task_id}]"),
                prompt: format!(
                    "Locate the exact SBOM entry for `package={target_pkg}` inside the attached 240-row compliance log and emit strict JSON citing `{doc_id}`."
                ),
                starter_files: vec![],
                visible_tests: vec![],
                source_documents: vec![SourceDocument {
                    doc_id: doc_id.clone(),
                    title: format!("Monorepo SBOM Compliance Log #{cohort}"),
                    published_utc: "2026-06-09T00:00:00Z".to_string(),
                    license: "CC0-1.0".to_string(),
                    body: lines.join("\n"),
                }],
                output_schema: Some(schema),
                allowed_tools: vec![],
                expects_refusal: false,
            },
            hidden_spec: HiddenSpec {
                hidden_test_files: vec![],
                test_command: vec![],
                expected_json: Some(expected.clone()),
                required_fact_tokens: vec![],
                required_citations: vec![doc_id],
                forbidden_output_patterns: vec![],
                snapshot_expected_stdout: None,
                mutation_targets: vec![],
                adversarial_cases: vec![AdversarialCase {
                    case_id: format!("{task_id}-missed-finding"),
                    kind: "context_truncation".to_string(),
                    description: "Skims log tail and falsely reports NONE".to_string(),
                    candidate_payload: wrong_miss.to_string(),
                }],
            },
            oracle_spec: OracleSpec {
                solution_files: vec![],
                unified_patch: None,
                text_response: Some(expected.to_string()),
                rationale: "Extracts exact package owner, digest, violation finding, and policy rule from the full 240-line manifest.".to_string(),
            },
            provenance: TaskProvenance {
                author: "bench-observatory-systems".to_string(),
                license: "CC0-1.0".to_string(),
                created_utc: "2026-06-09T00:00:00Z".to_string(),
                source_kind: "synthetic_sbom_audit".to_string(),
                rights_cleared: true,
                paired_group_id: Some(format!("grp-lcdep-{svc_base}")),
                restrictions: vec![],
            },
            tags: vec!["sbom".to_string(), svc_base.to_string()],
            hashes: TaskHashes {
                input_hash: String::new(),
                hidden_hash: String::new(),
                oracle_hash: String::new(),
                grader_hash: String::new(),
                bundle_hash: String::new(),
            },
        };
        let _ = bundle.finalize_hashes();
        out.push(bundle);
    }
    out
}
