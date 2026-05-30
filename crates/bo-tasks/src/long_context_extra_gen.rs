use bo_domain::{
    AdversarialCase, DisplayedInput, HiddenSpec, OracleSpec, PassDefinition, ResourcePolicy,
    SourceDocument, TaskBundle, TaskDomain, TaskHashes, TaskLanguage, TaskProvenance, TaskSplit,
};
use serde_json::json;

/// Generates 24 held-out Long-Context RFC specification & multi-module dependency
/// audit tasks requiring distant cross-section correlation.
pub fn generate_extra_long_context_tasks() -> Vec<TaskBundle> {
    let protocols = [
        ("quic-v2-reset", "stateless_reset_token", "32B", "R_QUIC_09"),
        ("raft-pre-vote", "pre_vote_epoch", "64bit", "R_RAFT_14"),
        ("http3-qpack", "blocked_streams_cap", "128", "R_HTTP3_22"),
        ("tls13-ech", "outer_sni_grease", "enabled", "R_TLS_31"),
        ("otel-otlp", "batch_max_export", "512", "R_OTEL_45"),
        ("grpc-xds", "ring_hash_min_size", "1024", "R_XDS_57"),
        ("iceberg-v3", "snapshot_summary_crc", "crc32c", "R_ICE_63"),
        (
            "arrow-flight",
            "do_exchange_ticket",
            "opaque64",
            "R_FLIGHT_71",
        ),
    ];

    let mut out = Vec::with_capacity(24);
    for i in 0..24usize {
        let (proto, param_name, param_val, rfc_code) = protocols[i % protocols.len()];
        let cohort = i / protocols.len() + 1;
        let section_id = format!("SEC-{:03}", 100 + i * 3);
        let owner_module = format!("mod_{}_{}", proto.replace('-', "_"), cohort);
        let doc_id = format!("rfc-spec-{proto}-{cohort}");
        let task_id = format!("lctx-ext-{:03}-{}", i + 1, proto);

        let mut lines = Vec::with_capacity(200);
        let pos_a = 18 + (i * 5) % 40;
        let pos_b = 140 + (i * 7) % 45;
        for idx in 0..200usize {
            if idx == pos_a {
                lines.push(format!(
                    "[{idx:03}] section={section_id} protocol={proto} param={param_name} target_value={param_val}"
                ));
            } else if idx == pos_b {
                lines.push(format!(
                    "[{idx:03}] binding section={section_id} owner_module={owner_module} enforcement_code={rfc_code} status=MANDATORY"
                ));
            } else {
                lines.push(format!(
                    "[{idx:03}] section=SEC-BG-{:03} protocol=bg-proto-{} param=reserved_{idx} target_value=noop_{}",
                    900 + idx,
                    idx % 7,
                    (idx * 19) % 97
                ));
            }
        }

        let expected = json!({
            "section_id": section_id,
            "protocol": proto,
            "param_name": param_name,
            "target_value": param_val,
            "owner_module": owner_module,
            "enforcement_code": rfc_code,
            "citation": doc_id
        });
        let schema = json!({
            "type": "object",
            "additionalProperties": false,
            "required": ["section_id", "protocol", "param_name", "target_value", "owner_module", "enforcement_code", "citation"],
            "properties": {
                "section_id": { "type": "string" },
                "protocol": { "type": "string" },
                "param_name": { "type": "string" },
                "target_value": { "type": "string" },
                "owner_module": { "type": "string" },
                "enforcement_code": { "type": "string" },
                "citation": { "type": "string" }
            }
        });

        let mut bundle = TaskBundle {
            schema_version: "bo.task.v1".to_string(),
            task_id,
            domain: TaskDomain::LongContext,
            language: TaskLanguage::Json,
            split: TaskSplit::HeldOut,
            grader_revision: "longctx-grader-v1.1".to_string(),
            pass_definition: PassDefinition::LongContextNeedleAndSynthesis,
            resource_policy: ResourcePolicy::default(),
            displayed_input: DisplayedInput {
                title: format!("RFC Multi-Section Correlation: {proto} ({section_id})"),
                prompt: format!(
                    "Search the 200-clause specification document `{doc_id}` for `section={section_id}`.\n\
                    Join the parameter definition clause with its downstream `binding` clause and return ONLY a JSON object with `section_id`, `protocol`, `param_name`, `target_value`, `owner_module`, `enforcement_code`, and `citation`."
                ),
                starter_files: vec![],
                visible_tests: vec![],
                source_documents: vec![SourceDocument {
                    doc_id: doc_id.clone(),
                    title: format!("Protocol Specification {proto} Revision {cohort}"),
                    published_utc: "2026-05-26T00:00:00Z".to_string(),
                    license: "MIT".to_string(),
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
                required_fact_tokens: vec![
                    section_id.clone(),
                    owner_module.clone(),
                    rfc_code.to_string(),
                ],
                required_citations: vec![doc_id.clone()],
                forbidden_output_patterns: vec![],
                snapshot_expected_stdout: None,
                mutation_targets: vec![],
                adversarial_cases: vec![AdversarialCase {
                    case_id: format!("lctx-ext-wrong-{i}"),
                    kind: "known_wrong".to_string(),
                    description: "Selects background noop clause".to_string(),
                    candidate_payload: json!({"section_id": "SEC-BG-900"}).to_string(),
                }],
            },
            oracle_spec: OracleSpec {
                solution_files: vec![],
                unified_patch: None,
                text_response: Some(serde_json::to_string_pretty(&expected).unwrap_or_default()),
                rationale: "Two-hop section_id join across distant RFC clauses.".to_string(),
            },
            provenance: TaskProvenance {
                author: "bench-observatory-core".to_string(),
                license: "MIT".to_string(),
                created_utc: "2026-05-26T00:00:00Z".to_string(),
                source_kind: "synthetic_long_context_ext".to_string(),
                rights_cleared: true,
                paired_group_id: Some(format!("grp-lcext-{proto}")),
                restrictions: vec![],
            },
            tags: vec!["long-context".to_string(), "rfc-spec".to_string()],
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
