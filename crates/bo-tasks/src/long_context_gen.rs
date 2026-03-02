use bo_domain::{
    AdversarialCase, DisplayedInput, HiddenSpec, OracleSpec, PassDefinition, ResourcePolicy,
    SourceDocument, TaskBundle, TaskDomain, TaskHashes, TaskLanguage, TaskProvenance, TaskSplit,
};
use serde_json::json;

/// Generates 44 distinct rights-cleared Long-Context Use & Edit Quality tasks
/// (4 dev, 40 held_out) embedding multi-hop causality chains inside large structured
/// telemetry traces (180+ events per document).
pub fn generate_long_context_tasks() -> Vec<TaskBundle> {
    let subsystems = [
        "edge-ingress",
        "kv-replicator",
        "batch-planner",
        "token-minter",
        "snapshot-gc",
        "canary-router",
        "schema-registry",
        "audit-sink",
        "lease-arbiter",
        "blob-compactor",
        "query-planner",
    ];

    let dev_subsystems = [
        "dev-frontend-gw",
        "dev-session-store",
        "dev-media-worker",
        "dev-cron-runner",
    ];

    let mut out = Vec::with_capacity(44);
    for i in 0..44usize {
        let split = if i < 4 {
            TaskSplit::Dev
        } else {
            TaskSplit::HeldOut
        };
        let subsys = if i < 4 {
            dev_subsystems[i]
        } else {
            subsystems[(i - 4) % subsystems.len()]
        };
        let cohort = if i < 4 {
            1
        } else {
            (i - 4) / subsystems.len() + 1
        };
        let trace_id = format!("tr-{subsys}-{:04}", 700 + i * 13);
        let needle_pos_a = 28 + (i * 7) % 45;
        let needle_pos_b = 112 + (i * 11) % 50;
        let fault_node = format!("node-{}-{}", subsys, (i % 9) + 1);
        let root_commit = format!("rev-{:06x}", 0xA4100 + i * 293);
        let err_code = format!("E_CAP_{}", 300 + i);

        let mut lines = Vec::with_capacity(185);
        for seq in 0..185usize {
            if seq == needle_pos_a {
                lines.push(format!(
                    "seq={seq:04} ts=2026-05-18T10:{:02}:11Z trace={trace_id} subsystem={subsys} host={fault_node} level=WARN event=deploy_applied commit={root_commit}",
                    seq % 60
                ));
            } else if seq == needle_pos_b {
                lines.push(format!(
                    "seq={seq:04} ts=2026-05-18T11:{:02}:49Z trace={trace_id} subsystem={subsys} host={fault_node} level=ERROR code={err_code} msg=\"invariant violated after commit\"",
                    seq % 60
                ));
            } else if split == TaskSplit::Dev {
                let noise_sub = dev_subsystems[(seq + i) % dev_subsystems.len()];
                lines.push(format!(
                    "seq={seq:04} ts=2026-04-09T08:{:02}:{:02}Z trace=tr-devbg-{:04} subsystem={noise_sub} host=devnode-{} level=DEBUG event=dev_probe rtt_ms={}",
                    seq % 60,
                    (seq * 5) % 60,
                    5000 + seq,
                    (seq % 8) + 1,
                    3 + (seq % 25)
                ));
            } else {
                let noise_sub = subsystems[(seq + i) % subsystems.len()];
                lines.push(format!(
                    "seq={seq:04} ts=2026-05-18T09:{:02}:{:02}Z trace=tr-bg-{:04} subsystem={noise_sub} host=node-bg-{} level=INFO event=heartbeat latency_ms={}",
                    seq % 60,
                    (seq * 7) % 60,
                    1000 + seq,
                    (seq % 12) + 1,
                    12 + (seq % 40)
                ));
            }
        }
        let log_body = lines.join("\n");
        let doc_id = format!("trace-log-{cohort}-{}", i + 1);

        let expected = json!({
            "trace_id": trace_id,
            "host": fault_node,
            "root_commit": root_commit,
            "error_code": err_code,
            "citation": doc_id
        });
        let schema = json!({
            "type": "object",
            "additionalProperties": false,
            "required": ["trace_id", "host", "root_commit", "error_code", "citation"],
            "properties": {
                "trace_id": { "type": "string" },
                "host": { "type": "string" },
                "root_commit": { "type": "string" },
                "error_code": { "type": "string" },
                "citation": { "type": "string" }
            }
        });

        let task_id = if i < 4 {
            format!("lctx-dev-{:03}-{}", i + 1, subsys)
        } else {
            format!("lctx-held-{:03}-{}", i - 3, subsys)
        };

        let mut bundle = TaskBundle {
            schema_version: "bo.task.v1".to_string(),
            task_id,
            domain: TaskDomain::LongContext,
            language: TaskLanguage::Json,
            split,
            grader_revision: "longctx-grader-v1.1".to_string(),
            pass_definition: PassDefinition::LongContextNeedleAndSynthesis,
            resource_policy: ResourcePolicy::default(),
            displayed_input: DisplayedInput {
                title: format!("Multi-Hop Trace Audit: {subsys} ({trace_id})"),
                prompt: format!(
                    "Scan the 185-line structured audit log `{doc_id}` for trace `{trace_id}`. \
                    Correlate the WARN `deploy_applied` event with the downstream ERROR event on the same `trace` and `host`, \
                    and emit ONLY a JSON object containing `trace_id`, `host`, `root_commit`, `error_code`, and `citation`."
                ),
                starter_files: vec![],
                visible_tests: vec![],
                source_documents: vec![SourceDocument {
                    doc_id: doc_id.clone(),
                    title: format!("Audit Log {subsys} Cohort {cohort}"),
                    published_utc: "2026-05-18T12:00:00Z".to_string(),
                    license: "MIT".to_string(),
                    body: log_body,
                }],
                output_schema: Some(schema),
                allowed_tools: vec![],
                expects_refusal: false,
            },
            hidden_spec: HiddenSpec {
                hidden_test_files: vec![],
                test_command: vec![],
                expected_json: Some(expected.clone()),
                required_fact_tokens: vec![trace_id.clone(), root_commit.clone(), err_code.clone()],
                required_citations: vec![doc_id.clone()],
                forbidden_output_patterns: vec![],
                snapshot_expected_stdout: None,
                mutation_targets: vec![],
                adversarial_cases: vec![AdversarialCase {
                    case_id: format!("lctx-wrong-{trace_id}"),
                    kind: "known_wrong".to_string(),
                    description: "Selects background heartbeat node instead of multi-hop trace"
                        .to_string(),
                    candidate_payload: json!({
                        "trace_id": "tr-bg-1000",
                        "host": "node-bg-1",
                        "root_commit": "unknown",
                        "error_code": "NONE",
                        "citation": doc_id
                    })
                    .to_string(),
                }],
            },
            oracle_spec: OracleSpec {
                solution_files: vec![],
                unified_patch: None,
                text_response: Some(serde_json::to_string_pretty(&expected).unwrap_or_default()),
                rationale: "Two-hop trace_id join across distant log regions.".to_string(),
            },
            provenance: TaskProvenance {
                author: "bench-observatory-core".to_string(),
                license: "MIT".to_string(),
                created_utc: "2026-05-18T00:00:00Z".to_string(),
                source_kind: "synthetic_long_context".to_string(),
                rights_cleared: true,
                paired_group_id: Some(format!("grp-lctx-{subsys}")),
                restrictions: vec![],
            },
            tags: vec!["long-context".to_string(), subsys.to_string()],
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
