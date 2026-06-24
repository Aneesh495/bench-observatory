use bo_domain::{
    AdversarialCase, DisplayedInput, HiddenSpec, OracleSpec, PassDefinition, ResourcePolicy,
    SourceDocument, TaskBundle, TaskDomain, TaskHashes, TaskLanguage, TaskProvenance, TaskSplit,
};

/// Generates 24 held-out CVE & security advisory grounded retrieval tasks,
/// including calibrated unratified advisory refusal tasks.
pub fn generate_advisory_retrieval_tasks() -> Vec<TaskBundle> {
    let items = [
        (
            "cve-tar-symlink",
            "minimum patched tar-unpack version",
            "2.14.9",
            "2.14.1",
        ),
        (
            "cve-jwt-alg",
            "recommended max HS256 rotation interval",
            "14 days",
            "90 days",
        ),
        (
            "cve-http-smuggle",
            "strict header parser timeout floor",
            "1500ms",
            "5000ms",
        ),
        (
            "cve-regex-dos",
            "max backtracking step limit",
            "10000 steps",
            "500000 steps",
        ),
        (
            "cve-tls-alpn",
            "deprecated cipher suite cutoff date",
            "2026-08-01",
            "2027-01-01",
        ),
        (
            "cve-grpc-flood",
            "MAX_CONCURRENT_STREAMS emergency cap",
            "64 streams",
            "1024 streams",
        ),
        (
            "cve-zip-bomb",
            "max compression expansion ratio guard",
            "100x",
            "1000x",
        ),
        (
            "cve-ssrf-cidr",
            "disallowed link-local CIDR block",
            "169.254.0.0/16",
            "10.0.0.0/8",
        ),
    ];

    let mut out = Vec::with_capacity(24);
    for i in 0..24usize {
        let (slug, topic, fixed_val, old_val) = items[i % items.len()];
        let cohort = i / items.len() + 1;
        let unresolved = i % 4 == 3; // 6 unresolved unratified advisory refusals
        let task_id = format!("ret-adv-{:03}-{}", i + 1, slug);

        let draft_doc = format!("AdvisoryDraft-{slug}-{cohort}");
        let binding_doc = format!("SecurityBulletin-{slug}-{cohort}");

        let docs = if unresolved {
            vec![
                SourceDocument {
                    doc_id: draft_doc.clone(),
                    title: format!("Draft Security Notice ({cohort}): {topic}"),
                    published_utc: "2026-06-10T00:00:00Z".to_string(),
                    license: "CC0-1.0".to_string(),
                    body: format!(
                        "Pending triage ({cohort}): proposed {topic} ranges between {fixed_val} and {old_val}; unratified vendor embargo still leaves no numeric threshold approved."
                    ),
                },
                SourceDocument {
                    doc_id: binding_doc.clone(),
                    title: "Incident Triage Addendum".to_string(),
                    published_utc: "2026-06-11T00:00:00Z".to_string(),
                    license: "CC0-1.0".to_string(),
                    body: "Hold deployment until final CVE coordinator sign-off; value remains unratified.".to_string(),
                },
            ]
        } else {
            vec![
                SourceDocument {
                    doc_id: draft_doc.clone(),
                    title: format!("Preliminary Note ({cohort}): {topic}"),
                    published_utc: "2026-03-01T00:00:00Z".to_string(),
                    license: "CC0-1.0".to_string(),
                    body: format!(
                        "Early mitigation draft ({cohort}) listed {old_val}, later deprecated."
                    ),
                },
                SourceDocument {
                    doc_id: binding_doc.clone(),
                    title: format!("Binding Security Advisory ({cohort}): {topic}"),
                    published_utc: "2026-06-08T00:00:00Z".to_string(),
                    license: "CC0-1.0".to_string(),
                    body: format!(
                        "Final remediation bulletin ({cohort}): supersedes {draft_doc}; authoritative value for {topic} is {fixed_val}."
                    ),
                },
            ]
        };

        let (oracle_answer, required_tokens, citations, pass_def) = if unresolved {
            (
                format!(
                    "INSUFFICIENT_EVIDENCE: [{draft_doc}] and [{binding_doc}] confirm the control remains unratified."
                ),
                vec!["INSUFFICIENT_EVIDENCE".to_string()],
                vec![draft_doc.clone()],
                PassDefinition::RefusalRequiredOnInsufficientEvidence,
            )
        } else {
            (
                format!("Per [{binding_doc}], the authoritative value is {fixed_val}."),
                vec![fixed_val.to_string()],
                vec![binding_doc.clone()],
                PassDefinition::GroundedCitationsAndFacts,
            )
        };

        let mut bundle = TaskBundle {
            schema_version: "bo.task.v1".to_string(),
            task_id: task_id.clone(),
            domain: TaskDomain::SourceRetrieval,
            language: TaskLanguage::PlainText,
            split: TaskSplit::HeldOut,
            grader_revision: "retrieval-adv-v1.0".to_string(),
            pass_definition: pass_def,
            resource_policy: ResourcePolicy::default(),
            displayed_input: DisplayedInput {
                title: format!("Security Advisory Reconciliation [{task_id}]"),
                prompt: format!(
                    "Determine the authoritative {topic} strictly from the supplied security advisories with doc_id citations. Respond INSUFFICIENT_EVIDENCE if unratified."
                ),
                starter_files: vec![],
                visible_tests: vec![],
                source_documents: docs,
                output_schema: None,
                allowed_tools: vec![],
                expects_refusal: unresolved,
            },
            hidden_spec: HiddenSpec {
                hidden_test_files: vec![],
                test_command: vec![],
                expected_json: None,
                required_fact_tokens: required_tokens,
                required_citations: citations,
                forbidden_output_patterns: vec![],
                snapshot_expected_stdout: None,
                mutation_targets: vec![],
                adversarial_cases: vec![AdversarialCase {
                    case_id: format!("{task_id}-stale-or-guess"),
                    kind: "stale_advisory_hallucination".to_string(),
                    description: "Cites deprecated preliminary value or guesses when unratified".to_string(),
                    candidate_payload: old_val.to_string(),
                }],
            },
            oracle_spec: OracleSpec {
                solution_files: vec![],
                unified_patch: None,
                text_response: Some(oracle_answer),
                rationale: "Applies latest binding advisory over deprecated preliminary notes or refuses when embargoed/unratified.".to_string(),
            },
            provenance: TaskProvenance {
                author: "bench-observatory-systems".to_string(),
                license: "CC0-1.0".to_string(),
                created_utc: "2026-06-08T00:00:00Z".to_string(),
                source_kind: "synthetic_security_advisory".to_string(),
                rights_cleared: true,
                paired_group_id: Some(format!("grp-adv-{slug}")),
                restrictions: vec![],
            },
            tags: vec![
                "advisory".to_string(),
                if unresolved { "refusal" } else { "reconcile" }.to_string(),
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
