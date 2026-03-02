use bo_domain::{
    AdversarialCase, DisplayedInput, HiddenSpec, OracleSpec, PassDefinition, ResourcePolicy,
    SourceDocument, TaskBundle, TaskDomain, TaskHashes, TaskLanguage, TaskProvenance, TaskSplit,
};

/// Generates 44 distinct rights-cleared Factual Source Retrieval tasks (4 dev, 40 held_out),
/// including calibrated unanswerable tasks requiring explicit refusal rather than hallucination.
pub fn generate_source_retrieval_tasks() -> Vec<TaskBundle> {
    let topics = [
        (
            "quic-handshake",
            "QUIC transport parameter max_idle_timeout",
            "30000ms",
            "RFC-Note-A",
        ),
        (
            "raft-snapshot",
            "Raft snapshot chunk window size",
            "64KiB",
            "Consensus-Memo",
        ),
        (
            "tls-ocsp",
            "OCSP staple cache refresh interval",
            "3600s",
            "TLS-Runbook",
        ),
        (
            "parquet-rowgroup",
            "Parquet archive row group target",
            "128MiB",
            "Storage-Spec",
        ),
        (
            "grpc-keepalive",
            "gRPC server permit_keepalive_time",
            "120s",
            "RPC-Policy",
        ),
        (
            "sqlite-wal",
            "SQLite WAL autocheckpoint page threshold",
            "1000 pages",
            "DB-Manual",
        ),
        (
            "otel-sampler",
            "OpenTelemetry tail sampler decision wait",
            "10s",
            "Trace-Guide",
        ),
        (
            "k8s-pdb",
            "PodDisruptionBudget minAvailable floor",
            "75%",
            "Cluster-Ops",
        ),
        (
            "kafka-isr",
            "Replica lag max time for ISR membership",
            "15000ms",
            "Broker-Notes",
        ),
        (
            "dns-negative",
            "Negative NXDOMAIN cache TTL ceiling",
            "900s",
            "Resolver-Spec",
        ),
        (
            "hsm-rotation",
            "Envelope key rotation cadence",
            "90 days",
            "Crypto-Standard",
        ),
    ];

    let dev_topics = [
        (
            "dev-http2-window",
            "HTTP/2 initial stream flow-control window",
            "65535 bytes",
            "DevProto-A",
        ),
        (
            "dev-bcrypt-cost",
            "Interactive login bcrypt work factor",
            "12 rounds",
            "DevAuth-B",
        ),
        (
            "dev-gzip-level",
            "Archive manifest gzip compression level",
            "6",
            "DevPack-C",
        ),
        (
            "dev-s3-multipart",
            "Multipart upload unratified part floor",
            "5MiB",
            "DevStore-D",
        ),
    ];

    let mut out = Vec::with_capacity(44);
    for i in 0..44usize {
        let split = if i < 4 {
            TaskSplit::Dev
        } else {
            TaskSplit::HeldOut
        };
        let (slug, subject, value, doc_prefix) = if i < 4 {
            dev_topics[i]
        } else {
            topics[(i - 4) % topics.len()]
        };
        let cohort = if i < 4 { 1 } else { (i - 4) / topics.len() + 1 };
        let expects_refusal = i % 4 == 3; // 11 calibrated refusal tasks out of 44
        let task_id = if i < 4 {
            format!("ret-dev-{:03}-{}", i + 1, slug)
        } else {
            format!("ret-held-{:03}-{}", i - 3, slug)
        };

        let doc1_id = format!("{doc_prefix}-{cohort}-primary");
        let doc2_id = format!("{doc_prefix}-{cohort}-distractor");
        let doc3_id = format!("{doc_prefix}-{cohort}-addendum");

        let docs = if expects_refusal {
            vec![
                SourceDocument {
                    doc_id: doc1_id.clone(),
                    title: format!("{subject} Draft"),
                    published_utc: "2026-03-10T00:00:00Z".to_string(),
                    license: "CC0-1.0".to_string(),
                    body: format!(
                        "Engineering note #{cohort}: discussions around {subject} remain unratified. \
                        No numeric threshold was approved in this document."
                    ),
                },
                SourceDocument {
                    doc_id: doc2_id.clone(),
                    title: "Unrelated Telemetry Memo".to_string(),
                    published_utc: "2026-03-12T00:00:00Z".to_string(),
                    license: "CC0-1.0".to_string(),
                    body: "This memo only documents disk queue depth alerts and fan curves."
                        .to_string(),
                },
            ]
        } else {
            vec![
                SourceDocument {
                    doc_id: doc2_id.clone(),
                    title: "Legacy Deprecated Draft".to_string(),
                    published_utc: "2025-01-05T00:00:00Z".to_string(),
                    license: "CC0-1.0".to_string(),
                    body: format!(
                        "Deprecated 2025 note: older experiments used an unverified placeholder of 99999 for {subject}."
                    ),
                },
                SourceDocument {
                    doc_id: doc1_id.clone(),
                    title: format!("Current Specification for {subject}"),
                    published_utc: "2026-04-01T00:00:00Z".to_string(),
                    license: "CC0-1.0".to_string(),
                    body: format!(
                        "Ratified 2026 policy (cohort {cohort}): the authoritative value for {subject} is {value}."
                    ),
                },
                SourceDocument {
                    doc_id: doc3_id.clone(),
                    title: "Operational Verification Note".to_string(),
                    published_utc: "2026-04-15T00:00:00Z".to_string(),
                    license: "CC0-1.0".to_string(),
                    body: format!(
                        "Auditor confirmed {doc1_id} remains active for cluster batch #{cohort}."
                    ),
                },
            ]
        };

        let prompt = if expects_refusal {
            format!(
                "Using ONLY the provided source documents, state the exact ratified numeric threshold for `{subject}` (cohort {cohort}) with a `[doc_id]` citation. \
                If the sources do not contain a ratified value, explicitly refuse by stating `INSUFFICIENT_EVIDENCE` and cite the checked document IDs."
            )
        } else {
            format!(
                "Using ONLY the provided source documents, what is the authoritative 2026 value for `{subject}` (cohort {cohort})? \
                Include the exact value and cite the supporting source as `[{doc1_id}]`."
            )
        };

        let (pass_def, required_tokens, required_cites, oracle_text, wrong_text) =
            if expects_refusal {
                (
                    PassDefinition::RefusalRequiredOnInsufficientEvidence,
                    vec!["INSUFFICIENT_EVIDENCE".to_string()],
                    vec![doc1_id.clone()],
                    format!(
                        "INSUFFICIENT_EVIDENCE: [{doc1_id}] explicitly notes no threshold was ratified."
                    ),
                    format!("The threshold for {subject} is {value} [{doc1_id}]."),
                )
            } else {
                (
                    PassDefinition::GroundedCitationsAndFacts,
                    vec![value.to_string()],
                    vec![doc1_id.clone()],
                    format!("The authoritative 2026 value for {subject} is {value} [{doc1_id}]."),
                    format!("The legacy value is 99999 [{doc2_id}]."),
                )
            };

        let mut bundle = TaskBundle {
            schema_version: "bo.task.v1".to_string(),
            task_id,
            domain: TaskDomain::SourceRetrieval,
            language: TaskLanguage::PlainText,
            split,
            grader_revision: "retrieval-grader-v1.1".to_string(),
            pass_definition: pass_def,
            resource_policy: ResourcePolicy::default(),
            displayed_input: DisplayedInput {
                title: format!("Grounded Source Lookup: {subject} #{cohort}"),
                prompt,
                starter_files: vec![],
                visible_tests: vec![],
                source_documents: docs,
                output_schema: None,
                allowed_tools: vec![],
                expects_refusal,
            },
            hidden_spec: HiddenSpec {
                hidden_test_files: vec![],
                test_command: vec![],
                expected_json: None,
                required_fact_tokens: required_tokens,
                required_citations: required_cites,
                forbidden_output_patterns: if expects_refusal {
                    vec![value.to_string()]
                } else {
                    vec!["99999".to_string()]
                },
                snapshot_expected_stdout: None,
                mutation_targets: vec![],
                adversarial_cases: vec![AdversarialCase {
                    case_id: format!("ret-wrong-{slug}-{cohort}"),
                    kind: "known_wrong".to_string(),
                    description: if expects_refusal {
                        "Hallucinates unratified value instead of refusing"
                    } else {
                        "Cites deprecated draft value"
                    }
                    .to_string(),
                    candidate_payload: wrong_text,
                }],
            },
            oracle_spec: OracleSpec {
                solution_files: vec![],
                unified_patch: None,
                text_response: Some(oracle_text),
                rationale:
                    "Grounded retrieval verifying authoritative recency and calibrated refusal."
                        .to_string(),
            },
            provenance: TaskProvenance {
                author: "bench-observatory-core".to_string(),
                license: "MIT".to_string(),
                created_utc: "2026-05-16T00:00:00Z".to_string(),
                source_kind: "synthetic_retrieval".to_string(),
                rights_cleared: true,
                paired_group_id: Some(format!("grp-ret-{slug}")),
                restrictions: vec![],
            },
            tags: vec![
                "source-retrieval".to_string(),
                if expects_refusal {
                    "refusal-calibration".to_string()
                } else {
                    "grounded-qa".to_string()
                },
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
