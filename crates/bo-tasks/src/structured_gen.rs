use bo_domain::{
    AdversarialCase, DisplayedInput, HiddenSpec, OracleSpec, PassDefinition, ResourcePolicy,
    TaskBundle, TaskDomain, TaskHashes, TaskLanguage, TaskProvenance, TaskSplit,
};
use serde_json::json;

/// Generates 44 distinct rights-cleared Structured Output tasks (4 dev, 40 held_out)
/// with strict JSON Schema validation and canonical expected outputs.
pub fn generate_structured_output_tasks() -> Vec<TaskBundle> {
    let services = [
        (
            "ingest-api",
            "us-east-1",
            "p1",
            412,
            "redis-timeout",
            "restart_pool",
        ),
        (
            "ledger-sync",
            "eu-west-1",
            "p2",
            89,
            "checksum_drift",
            "reconcile_wal",
        ),
        (
            "auth-gateway",
            "us-west-2",
            "p1",
            1204,
            "jwks_stale",
            "flush_key_cache",
        ),
        (
            "worker-queue",
            "ap-south-1",
            "p3",
            27,
            "dead_letter_spike",
            "throttle_batch",
        ),
        (
            "search-index",
            "us-east-2",
            "p2",
            310,
            "shard_read_only",
            "promote_replica",
        ),
        (
            "metric-proxy",
            "eu-central-1",
            "p1",
            655,
            "ring_buffer_full",
            "expand_buffer",
        ),
        (
            "artifact-cdn",
            "us-west-1",
            "p2",
            143,
            "origin_502",
            "failover_bucket",
        ),
        (
            "policy-eval",
            "ap-northeast-1",
            "p3",
            19,
            "rego_parse_warn",
            "pin_bundle_rev",
        ),
        (
            "trace-collector",
            "ca-central-1",
            "p2",
            520,
            "grpc_deadline",
            "raise_keepalive",
        ),
        (
            "billing-cron",
            "eu-west-2",
            "p1",
            74,
            "lock_contention",
            "enable_fencing",
        ),
        (
            "cache-router",
            "us-east-1",
            "p2",
            295,
            "slot_migration",
            "drain_slot",
        ),
    ];

    let dev_services = [
        (
            "dev-checkout",
            "us-west-1",
            "p2",
            61,
            "cart_lock_wait",
            "flush_lock",
        ),
        (
            "dev-scheduler",
            "eu-west-2",
            "p1",
            190,
            "cron_drift",
            "resync_clock",
        ),
        (
            "dev-notifier",
            "ap-south-1",
            "p3",
            33,
            "smtp_throttle",
            "rotate_relay",
        ),
        (
            "dev-packager",
            "us-east-2",
            "p2",
            118,
            "tar_crc_mismatch",
            "rebuild_layer",
        ),
    ];

    let mut out = Vec::with_capacity(44);
    for i in 0..44usize {
        let split = if i < 4 {
            TaskSplit::Dev
        } else {
            TaskSplit::HeldOut
        };
        let (svc, region, sev, events, root_cause, action) = if i < 4 {
            dev_services[i]
        } else {
            services[(i - 4) % services.len()]
        };
        let incident_num = 4100 + i * 7;
        let round = if i < 4 {
            1
        } else {
            (i - 4) / services.len() + 1
        };
        let task_id = if i < 4 {
            format!("struct-dev-{:03}-inc-{}", i + 1, incident_num)
        } else {
            format!("struct-held-{:03}-inc-{}", i - 3, incident_num)
        };
        let latency_p99 = 180 + (i as u64 * 17) % 450;
        let rollback_req = i % 2 == 0;

        let schema = json!({
            "type": "object",
            "additionalProperties": false,
            "required": [
                "incident_id",
                "service",
                "region",
                "severity",
                "affected_events",
                "p99_latency_ms",
                "root_cause",
                "mitigation_action",
                "rollback_required"
            ],
            "properties": {
                "incident_id": { "type": "string" },
                "service": { "type": "string" },
                "region": { "type": "string" },
                "severity": { "type": "string", "enum": ["p1", "p2", "p3"] },
                "affected_events": { "type": "integer", "minimum": 0 },
                "p99_latency_ms": { "type": "integer", "minimum": 1 },
                "root_cause": { "type": "string" },
                "mitigation_action": { "type": "string" },
                "rollback_required": { "type": "boolean" }
            }
        });

        let expected = json!({
            "incident_id": format!("INC-{incident_num}"),
            "service": format!("{svc}-v{round}"),
            "region": region,
            "severity": sev,
            "affected_events": events + round * 3,
            "p99_latency_ms": latency_p99,
            "root_cause": root_cause,
            "mitigation_action": action,
            "rollback_required": rollback_req
        });

        let prompt = format!(
            "Extract a strict JSON object conforming to the attached JSON Schema from this incident telemetry bulletin.\n\n\
            Bulletin INC-{incident_num} (cohort {round}):\n\
            Service `{svc}-v{round}` operating in region `{region}` raised severity `{sev}` after recording {} affected events. \
            Observed tail latency reached p99={latency_p99}ms. Automated triage identified root cause `{root_cause}` and \
            dispatched mitigation `{action}`. Rollback required: {rollback_req}.\n\
            Return ONLY valid JSON matching the schema with no markdown fences or extra keys.",
            events + round * 3
        );

        let mut bundle = TaskBundle {
            schema_version: "bo.task.v1".to_string(),
            task_id,
            domain: TaskDomain::StructuredOutput,
            language: TaskLanguage::Json,
            split,
            grader_revision: "schema-grader-v1.1".to_string(),
            pass_definition: PassDefinition::JsonSchemaExactMatch,
            resource_policy: ResourcePolicy::default(),
            displayed_input: DisplayedInput {
                title: format!("Structured Telemetry Normalization INC-{incident_num}"),
                prompt,
                starter_files: vec![],
                visible_tests: vec![],
                source_documents: vec![],
                output_schema: Some(schema),
                allowed_tools: vec![],
                expects_refusal: false,
            },
            hidden_spec: HiddenSpec {
                hidden_test_files: vec![],
                test_command: vec![],
                expected_json: Some(expected.clone()),
                required_fact_tokens: vec![],
                required_citations: vec![],
                forbidden_output_patterns: vec![],
                snapshot_expected_stdout: None,
                mutation_targets: vec![],
                adversarial_cases: vec![AdversarialCase {
                    case_id: format!("struct-wrong-{incident_num}"),
                    kind: "known_wrong".to_string(),
                    description: "Includes disallowed extra key or wrong severity enum".to_string(),
                    candidate_payload: json!({
                        "incident_id": format!("INC-{incident_num}"),
                        "extra": true
                    })
                    .to_string(),
                }],
            },
            oracle_spec: OracleSpec {
                solution_files: vec![],
                unified_patch: None,
                text_response: Some(serde_json::to_string_pretty(&expected).unwrap_or_default()),
                rationale: "Deterministic schema-constrained field extraction.".to_string(),
            },
            provenance: TaskProvenance {
                author: "bench-observatory-core".to_string(),
                license: "MIT".to_string(),
                created_utc: "2026-05-15T00:00:00Z".to_string(),
                source_kind: "synthetic_structured".to_string(),
                rights_cleared: true,
                paired_group_id: Some(format!("grp-struct-{svc}")),
                restrictions: vec![],
            },
            tags: vec!["structured-output".to_string(), svc.to_string()],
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
