use bo_domain::{
    AdversarialCase, DisplayedInput, HiddenSpec, OracleSpec, PassDefinition, ResourcePolicy,
    TaskBundle, TaskDomain, TaskHashes, TaskLanguage, TaskProvenance, TaskSplit,
};
use serde_json::json;

/// Generates 24 held-out Structured Output tasks normalizing IAM role trust policies into strict JSON.
pub fn generate_iam_policy_structured_tasks() -> Vec<TaskBundle> {
    let policies = [
        (
            "sandbox-runner",
            "allow",
            "svc:worker-pool",
            "s3:GetObject",
            "arn:bo:suites/*",
            true,
        ),
        (
            "grader-daemon",
            "allow",
            "svc:grader-core",
            "kms:Sign",
            "arn:bo:keys/signing",
            true,
        ),
        (
            "untrusted-guest",
            "deny",
            "role:candidate",
            "net:Outbound",
            "*",
            false,
        ),
        (
            "ledger-writer",
            "allow",
            "svc:audit-log",
            "fs:AppendOnly",
            "arn:bo:evidence/*",
            true,
        ),
        (
            "artifact-seal",
            "allow",
            "svc:sealer",
            "ed25519:Seal",
            "arn:bo:manifests/*",
            true,
        ),
        (
            "external-hook",
            "deny",
            "role:webhook",
            "iam:PassRole",
            "*",
            false,
        ),
        (
            "replay-worker",
            "allow",
            "svc:replayer",
            "sandbox:Exec",
            "arn:bo:snapshots/*",
            false,
        ),
        (
            "cleanup-gc",
            "allow",
            "svc:janitor",
            "fs:DeleteTemp",
            "arn:bo:scratch/*",
            true,
        ),
    ];

    let mut out = Vec::with_capacity(24);
    for i in 0..24usize {
        let (slug, effect, principal, action, resource, mfa) = policies[i % policies.len()];
        let cohort = i / policies.len() + 1;
        let statement_id = format!("stmt-{slug}-{cohort:02}");
        let task_id = format!("struct-iam-{:03}-{}", i + 1, slug);

        let schema = json!({
            "type": "object",
            "additionalProperties": false,
            "required": ["statement_id", "effect", "principal", "action", "resource_arn", "mfa_required"],
            "properties": {
                "statement_id": { "type": "string" },
                "effect": { "type": "string", "enum": ["allow", "deny"] },
                "principal": { "type": "string" },
                "action": { "type": "string" },
                "resource_arn": { "type": "string" },
                "mfa_required": { "type": "boolean" }
            }
        });

        let expected = json!({
            "statement_id": statement_id,
            "effect": effect,
            "principal": principal,
            "action": action,
            "resource_arn": resource,
            "mfa_required": mfa
        });

        let rule_txt = format!(
            "IAM-RULE id={statement_id} effect={effect} principal={principal} action={action} resource={resource} mfaRequired={mfa}"
        );

        let wrong_stub = json!({
            "statement_id": statement_id,
            "effect": effect
        });

        let mut bundle = TaskBundle {
            schema_version: "bo.task.v1".to_string(),
            task_id: task_id.clone(),
            domain: TaskDomain::StructuredOutput,
            language: TaskLanguage::Json,
            split: TaskSplit::HeldOut,
            grader_revision: "schema-iam-v1.0".to_string(),
            pass_definition: PassDefinition::JsonSchemaExactMatch,
            resource_policy: ResourcePolicy::default(),
            displayed_input: DisplayedInput {
                title: format!("IAM Policy Statement Extraction [{task_id}]"),
                prompt: format!(
                    "Normalize this IAM policy statement strictly as JSON matching the schema without markdown wrappers:\n\n{rule_txt}"
                ),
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
                forbidden_output_patterns: vec!["```".to_string()],
                snapshot_expected_stdout: None,
                mutation_targets: vec![],
                adversarial_cases: vec![AdversarialCase {
                    case_id: format!("{task_id}-partial"),
                    kind: "vacuous_schema".to_string(),
                    description: "Omits principal, action, resource_arn, and mfa_required"
                        .to_string(),
                    candidate_payload: wrong_stub.to_string(),
                }],
            },
            oracle_spec: OracleSpec {
                solution_files: vec![],
                unified_patch: None,
                text_response: Some(expected.to_string()),
                rationale: "Maps statement fields directly into strict IAM compliance schema."
                    .to_string(),
            },
            provenance: TaskProvenance {
                author: "bench-observatory-policy".to_string(),
                license: "MIT".to_string(),
                created_utc: "2026-06-22T00:00:00Z".to_string(),
                source_kind: "synthetic_iam_policy".to_string(),
                rights_cleared: true,
                paired_group_id: Some(format!("grp-iam-{slug}")),
                restrictions: vec![],
            },
            tags: vec!["iam".to_string(), slug.to_string()],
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
