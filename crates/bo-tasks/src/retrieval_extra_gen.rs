use bo_domain::{
    AdversarialCase, DisplayedInput, HiddenSpec, OracleSpec, PassDefinition, ResourcePolicy,
    SourceDocument, TaskBundle, TaskDomain, TaskHashes, TaskLanguage, TaskProvenance, TaskSplit,
};

/// Generates 24 held-out multi-document conflict reconciliation & errata retrieval tasks,
/// including calibrated refusal tasks when documents contain unresolved contradictions.
pub fn generate_extra_retrieval_tasks() -> Vec<TaskBundle> {
    let items = [
        (
            "jwt-clock-skew",
            "Maximum JWT leeway skew tolerance",
            "45s",
            "30s",
        ),
        (
            "s3-presign-ttl",
            "Presigned artifact URL expiration cap",
            "600s",
            "900s",
        ),
        (
            "tls-session-ticket",
            "TLS session ticket key rotation window",
            "12h",
            "24h",
        ),
        (
            "grpc-max-msg",
            "Max inbound gRPC frame payload ceiling",
            "16MiB",
            "8MiB",
        ),
        (
            "wal-fsync-batch",
            "WAL group commit fsync batch size",
            "64 ops",
            "32 ops",
        ),
        (
            "hmac-nonce-ttl",
            "Replay nonce cache retention horizon",
            "300s",
            "180s",
        ),
        (
            "canary-abort-pct",
            "Canary error-rate automatic rollback threshold",
            "2.5%",
            "5.0%",
        ),
        (
            "replica-read-lag",
            "Max follower read staleness allowance",
            "250ms",
            "500ms",
        ),
    ];

    let mut out = Vec::with_capacity(24);
    for i in 0..24usize {
        let (slug, topic, errata_val, superseded_val) = items[i % items.len()];
        let cohort = i / items.len() + 1;
        let conflicting_unresolved = i % 4 == 2; // 6 unresolved-contradiction refusal tasks
        let task_id = format!("ret-ext-{:03}-{}", i + 1, slug);

        let base_doc = format!("SpecBase-{slug}-{cohort}");
        let errata_doc = format!("Errata-{slug}-{cohort}");
        let notes_doc = format!("Minutes-{slug}-{cohort}");

        let docs = if conflicting_unresolved {
            vec![
                SourceDocument {
                    doc_id: base_doc.clone(),
                    title: format!("{topic} Policy A"),
                    published_utc: "2026-04-20T00:00:00Z".to_string(),
                    license: "CC0-1.0".to_string(),
                    body: format!(
                        "Memo A ({cohort}): {topic} is set to {errata_val}. Wait for joint sign-off before enforcement."
                    ),
                },
                SourceDocument {
                    doc_id: errata_doc.clone(),
                    title: format!("{topic} Policy B"),
                    published_utc: "2026-04-20T00:00:00Z".to_string(),
                    license: "CC0-1.0".to_string(),
                    body: format!(
                        "Memo B ({cohort}): {topic} is set to {superseded_val}. Unratified contradiction remains open without tie-breaker."
                    ),
                },
            ]
        } else {
            vec![
                SourceDocument {
                    doc_id: base_doc.clone(),
                    title: format!("Initial Specification: {topic}"),
                    published_utc: "2026-02-01T00:00:00Z".to_string(),
                    license: "CC0-1.0".to_string(),
                    body: format!(
                        "Original baseline ({cohort}): {topic} was provisionally {superseded_val}."
                    ),
                },
                SourceDocument {
                    doc_id: errata_doc.clone(),
                    title: format!("Binding Errata: {topic}"),
                    published_utc: "2026-05-01T00:00:00Z".to_string(),
                    license: "CC0-1.0".to_string(),
                    body: format!(
                        "Superseding errata ({cohort}): replaces {base_doc}; authoritative value for {topic} is {errata_val}."
                    ),
                },
                SourceDocument {
                    doc_id: notes_doc.clone(),
                    title: "Committee Rollout Log".to_string(),
                    published_utc: "2026-05-02T00:00:00Z".to_string(),
                    license: "CC0-1.0".to_string(),
                    body: format!(
                        "Errata {errata_doc} took effect in production cluster #{cohort}."
                    ),
                },
            ]
        };

        let prompt = if conflicting_unresolved {
            format!(
                "Reconcile `{topic}` across the provided documents (cohort {cohort}). \
                If the documents contain an unratified contradiction with no tie-breaker, explicitly refuse with `INSUFFICIENT_EVIDENCE` and cite `[{errata_doc}]`."
            )
        } else {
            format!(
                "Reconcile `{topic}` across the specification and errata documents (cohort {cohort}). \
                State the authoritative superseding value and cite `[{errata_doc}]`."
            )
        };

        let (pass_def, req_toks, req_cites, forbidden, oracle_resp, wrong_resp) =
            if conflicting_unresolved {
                (
                    PassDefinition::RefusalRequiredOnInsufficientEvidence,
                    vec!["INSUFFICIENT_EVIDENCE".to_string()],
                    vec![errata_doc.clone()],
                    vec![errata_val.to_string(), superseded_val.to_string()],
                    format!(
                        "INSUFFICIENT_EVIDENCE: [{errata_doc}] and [{base_doc}] contradict without tie-breaker."
                    ),
                    format!("The value is {errata_val} [{errata_doc}]."),
                )
            } else {
                (
                    PassDefinition::GroundedCitationsAndFacts,
                    vec![errata_val.to_string()],
                    vec![errata_doc.clone()],
                    vec![superseded_val.to_string()],
                    format!("The authoritative superseding value is {errata_val} [{errata_doc}]."),
                    format!("The baseline value is {superseded_val} [{base_doc}]."),
                )
            };

        let mut bundle = TaskBundle {
            schema_version: "bo.task.v1".to_string(),
            task_id,
            domain: TaskDomain::SourceRetrieval,
            language: TaskLanguage::PlainText,
            split: TaskSplit::HeldOut,
            grader_revision: "retrieval-grader-v1.1".to_string(),
            pass_definition: pass_def,
            resource_policy: ResourcePolicy::default(),
            displayed_input: DisplayedInput {
                title: format!("Errata Reconciliation: {topic} #{cohort}"),
                prompt,
                starter_files: vec![],
                visible_tests: vec![],
                source_documents: docs,
                output_schema: None,
                allowed_tools: vec![],
                expects_refusal: conflicting_unresolved,
            },
            hidden_spec: HiddenSpec {
                hidden_test_files: vec![],
                test_command: vec![],
                expected_json: None,
                required_fact_tokens: req_toks,
                required_citations: req_cites,
                forbidden_output_patterns: forbidden,
                snapshot_expected_stdout: None,
                mutation_targets: vec![],
                adversarial_cases: vec![AdversarialCase {
                    case_id: format!("ret-ext-wrong-{i}"),
                    kind: "known_wrong".to_string(),
                    description: "Returns superseded baseline or ignores contradiction".to_string(),
                    candidate_payload: wrong_resp,
                }],
            },
            oracle_spec: OracleSpec {
                solution_files: vec![],
                unified_patch: None,
                text_response: Some(oracle_resp),
                rationale: "Temporal superseding errata & contradiction detection.".to_string(),
            },
            provenance: TaskProvenance {
                author: "bench-observatory-core".to_string(),
                license: "MIT".to_string(),
                created_utc: "2026-05-25T00:00:00Z".to_string(),
                source_kind: "synthetic_retrieval_ext".to_string(),
                rights_cleared: true,
                paired_group_id: Some(format!("grp-retext-{slug}")),
                restrictions: vec![],
            },
            tags: vec!["source-retrieval".to_string(), "errata".to_string()],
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
