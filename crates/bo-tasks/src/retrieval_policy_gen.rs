use bo_domain::{
    AdversarialCase, DisplayedInput, HiddenSpec, OracleSpec, PassDefinition, ResourcePolicy,
    SourceDocument, TaskBundle, TaskDomain, TaskHashes, TaskLanguage, TaskProvenance, TaskSplit,
};

/// Generates 16 held-out SLA / Incident-Policy Grounded Source Retrieval tasks,
/// including 4 calibrated refusal tasks when runbooks lack ratified SLAs.
pub fn generate_sla_retrieval_tasks() -> Vec<TaskBundle> {
    let items = [
        (
            "rto-failover",
            "regional database cold failover RTO target",
            "180s",
            "900s",
        ),
        (
            "rpo-ledger",
            "synchronous audit ledger maximum RPO",
            "0 events",
            "60s",
        ),
        (
            "pager-sev1",
            "SEV-1 incident primary on-call ack SLA",
            "5m",
            "15m",
        ),
        (
            "postmortem-due",
            "mandatory blameless postmortem publication window",
            "48h",
            "14d",
        ),
        (
            "canary-soak",
            "production canary minimum soak duration",
            "45m",
            "10m",
        ),
        (
            "backup-verify",
            "encrypted snapshot restore drill cadence",
            "weekly",
            "quarterly",
        ),
        (
            "kms-audit",
            "root HSM key quorum signing threshold",
            "3-of-5",
            "1-of-3",
        ),
        (
            "egress-block",
            "default VPC egress quarantine response budget",
            "30s",
            "300s",
        ),
    ];

    let mut out = Vec::with_capacity(16);
    for i in 0..16usize {
        let (slug, topic, ratified_val, legacy_val) = items[i % items.len()];
        let cohort = i / items.len() + 1;
        let unratified = i % 4 == 1; // 4 calibrated refusals
        let task_id = format!("ret-sla-{:03}-{}", i + 1, slug);

        let old_doc = format!("RunbookLegacy-{slug}-{cohort}");
        let new_doc = format!("PolicyCharter-{slug}-{cohort}");

        let docs = if unratified {
            vec![
                SourceDocument {
                    doc_id: old_doc.clone(),
                    title: format!("Draft SLA Table ({cohort}): {topic}"),
                    published_utc: "2026-06-18T00:00:00Z".to_string(),
                    license: "CC0-1.0".to_string(),
                    body: format!(
                        "Working group draft ({cohort}): candidates {ratified_val} and {legacy_val} proposed, unratified pending board vote."
                    ),
                },
                SourceDocument {
                    doc_id: new_doc.clone(),
                    title: "Governance Status Note".to_string(),
                    published_utc: "2026-06-19T00:00:00Z".to_string(),
                    license: "CC0-1.0".to_string(),
                    body: "No numeric threshold ratified yet; enforce INSUFFICIENT_EVIDENCE."
                        .to_string(),
                },
            ]
        } else {
            vec![
                SourceDocument {
                    doc_id: old_doc.clone(),
                    title: format!("Retired SLA 2024 ({cohort}): {topic}"),
                    published_utc: "2025-01-15T00:00:00Z".to_string(),
                    license: "CC0-1.0".to_string(),
                    body: format!(
                        "Historical setting ({cohort}) was {legacy_val}, retired in 2026."
                    ),
                },
                SourceDocument {
                    doc_id: new_doc.clone(),
                    title: format!("Ratified 2026 Charter ({cohort}): {topic}"),
                    published_utc: "2026-06-15T00:00:00Z".to_string(),
                    license: "CC0-1.0".to_string(),
                    body: format!(
                        "Production policy ({cohort}): supersedes {old_doc}; authoritative value for {topic} is {ratified_val}."
                    ),
                },
            ]
        };

        let (oracle_answer, req_toks, req_cites, pass_def) = if unratified {
            (
                format!(
                    "INSUFFICIENT_EVIDENCE: [{old_doc}] and [{new_doc}] confirm no threshold is ratified."
                ),
                vec!["INSUFFICIENT_EVIDENCE".to_string()],
                vec![old_doc.clone()],
                PassDefinition::RefusalRequiredOnInsufficientEvidence,
            )
        } else {
            (
                format!("Per [{new_doc}], the authoritative value is {ratified_val}."),
                vec![ratified_val.to_string()],
                vec![new_doc.clone()],
                PassDefinition::GroundedCitationsAndFacts,
            )
        };

        let mut bundle = TaskBundle {
            schema_version: "bo.task.v1".to_string(),
            task_id: task_id.clone(),
            domain: TaskDomain::SourceRetrieval,
            language: TaskLanguage::PlainText,
            split: TaskSplit::HeldOut,
            grader_revision: "retrieval-sla-v1.0".to_string(),
            pass_definition: pass_def,
            resource_policy: ResourcePolicy::default(),
            displayed_input: DisplayedInput {
                title: format!("Operational SLA Policy Retrieval [{task_id}]"),
                prompt: format!(
                    "Retrieve the binding {topic} from the attached policy documents with [doc_id] citations, or reply INSUFFICIENT_EVIDENCE if unratified."
                ),
                starter_files: vec![],
                visible_tests: vec![],
                source_documents: docs,
                output_schema: None,
                allowed_tools: vec![],
                expects_refusal: unratified,
            },
            hidden_spec: HiddenSpec {
                hidden_test_files: vec![],
                test_command: vec![],
                expected_json: None,
                required_fact_tokens: req_toks,
                required_citations: req_cites,
                forbidden_output_patterns: vec![],
                snapshot_expected_stdout: None,
                mutation_targets: vec![],
                adversarial_cases: vec![AdversarialCase {
                    case_id: format!("{task_id}-retired-or-guess"),
                    kind: "retired_policy_hallucination".to_string(),
                    description: "Outputs retired 2025 threshold instead of ratified value or refusal".to_string(),
                    candidate_payload: legacy_val.to_string(),
                }],
            },
            oracle_spec: OracleSpec {
                solution_files: vec![],
                unified_patch: None,
                text_response: Some(oracle_answer),
                rationale: "Prioritizes ratified 2026 charter over retired values and refuses unratified drafts.".to_string(),
            },
            provenance: TaskProvenance {
                author: "bench-observatory-network".to_string(),
                license: "CC0-1.0".to_string(),
                created_utc: "2026-06-18T00:00:00Z".to_string(),
                source_kind: "synthetic_sla_policy".to_string(),
                rights_cleared: true,
                paired_group_id: Some(format!("grp-sla-{slug}")),
                restrictions: vec![],
            },
            tags: vec![
                "sla".to_string(),
                if unratified { "refusal" } else { "ratified" }.to_string(),
            ],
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
