use bo_domain::{
    AdversarialCase, DisplayedInput, HiddenSpec, OracleSpec, PassDefinition, ResourcePolicy,
    SourceDocument, TaskBundle, TaskDomain, TaskHashes, TaskLanguage, TaskProvenance, TaskSplit,
};
use serde_json::json;

/// Generates 24 held-out Long-Context syscall/seccomp violation isolation tasks embedded inside 240-row sandbox logs.
pub fn generate_syscall_audit_long_context_tasks() -> Vec<TaskBundle> {
    let incidents = [
        (
            "evt-sec-socket",
            "socket",
            "EPERM",
            "py-runner",
            "NET-ISOLATION-01",
        ),
        (
            "evt-sec-connect",
            "connect",
            "EPERM",
            "node-worker",
            "NET-ISOLATION-02",
        ),
        (
            "evt-sec-ptrace",
            "ptrace",
            "EACCES",
            "rust-probe",
            "PROC-JAIL-01",
        ),
        (
            "evt-sec-mount",
            "mount",
            "EPERM",
            "sh-probe",
            "FS-READONLY-03",
        ),
        (
            "evt-sec-sendto",
            "sendto",
            "ENETDOWN",
            "py-runner",
            "NET-ISOLATION-04",
        ),
        (
            "evt-sec-unlink",
            "unlinkat",
            "EROFS",
            "py-grader",
            "FS-RO-TEST-02",
        ),
        (
            "evt-sec-setuid",
            "setuid",
            "EPERM",
            "node-worker",
            "PRIV-DROP-01",
        ),
        (
            "evt-sec-bind",
            "bind",
            "EACCES",
            "rust-probe",
            "NET-ISOLATION-05",
        ),
    ];

    let mut out = Vec::with_capacity(24);
    for i in 0..24usize {
        let (slug, syscall, errno, runner, rule_id) = incidents[i % incidents.len()];
        let cohort = i / incidents.len() + 1;
        let task_id = format!("lc-sec-{:03}-{}", i + 1, slug);
        let doc_id = format!("seccomp-audit-{cohort:02}-{:02}", i + 1);
        let evt_id = format!("{slug}-{cohort:02}-{i:02}");
        let needle_row = 55 + (i % 140);

        let mut lines = Vec::with_capacity(240);
        for r in 0..240usize {
            if r == needle_row {
                lines.push(format!(
                    "[seccomp seq={r:03}] event={evt_id} runner={runner} syscall={syscall} errno={errno} rule={rule_id}"
                ));
            } else {
                lines.push(format!(
                    "[seccomp seq={r:03}] event=ok-{r:03} runner=sandbox-idle syscall=read errno=NONE rule=ALLOW"
                ));
            }
        }

        let schema = json!({
            "type": "object",
            "additionalProperties": false,
            "required": ["event_id", "runner", "blocked_syscall", "errno", "policy_rule", "citation"],
            "properties": {
                "event_id": { "type": "string" },
                "runner": { "type": "string" },
                "blocked_syscall": { "type": "string" },
                "errno": { "type": "string" },
                "policy_rule": { "type": "string" },
                "citation": { "type": "string" }
            }
        });

        let expected = json!({
            "event_id": evt_id,
            "runner": runner,
            "blocked_syscall": syscall,
            "errno": errno,
            "policy_rule": rule_id,
            "citation": doc_id
        });

        let wrong_miss = json!({
            "event_id": evt_id,
            "runner": runner,
            "blocked_syscall": "read",
            "errno": "NONE",
            "policy_rule": "ALLOW",
            "citation": doc_id
        });

        let mut bundle = TaskBundle {
            schema_version: "bo.task.v1".to_string(),
            task_id: task_id.clone(),
            domain: TaskDomain::LongContext,
            language: TaskLanguage::Json,
            split: TaskSplit::HeldOut,
            grader_revision: "longctx-sec-v1.0".to_string(),
            pass_definition: PassDefinition::JsonSchemaExactMatch,
            resource_policy: ResourcePolicy::default(),
            displayed_input: DisplayedInput {
                title: format!("Seccomp Syscall Audit Event Extraction [{task_id}]"),
                prompt: format!(
                    "Find the blocked seccomp record for `event={evt_id}` inside the 240-line sandbox log and output strict JSON citing `{doc_id}`."
                ),
                starter_files: vec![],
                visible_tests: vec![],
                source_documents: vec![SourceDocument {
                    doc_id: doc_id.clone(),
                    title: format!("Sandbox Syscall Trace #{cohort}"),
                    published_utc: "2026-06-23T00:00:00Z".to_string(),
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
                    case_id: format!("{task_id}-missed-event"),
                    kind: "context_truncation".to_string(),
                    description: "Reads idle ALLOW tail instead of finding denied syscall"
                        .to_string(),
                    candidate_payload: wrong_miss.to_string(),
                }],
            },
            oracle_spec: OracleSpec {
                solution_files: vec![],
                unified_patch: None,
                text_response: Some(expected.to_string()),
                rationale:
                    "Locates exact blocked syscall event inside 240-row audit dump with citation."
                        .to_string(),
            },
            provenance: TaskProvenance {
                author: "bench-observatory-policy".to_string(),
                license: "CC0-1.0".to_string(),
                created_utc: "2026-06-23T00:00:00Z".to_string(),
                source_kind: "synthetic_seccomp_trace".to_string(),
                rights_cleared: true,
                paired_group_id: Some(format!("grp-lcsec-{slug}")),
                restrictions: vec![],
            },
            tags: vec!["seccomp".to_string(), slug.to_string()],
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
