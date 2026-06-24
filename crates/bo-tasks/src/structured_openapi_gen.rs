use bo_domain::{
    AdversarialCase, DisplayedInput, HiddenSpec, OracleSpec, PassDefinition, ResourcePolicy,
    TaskBundle, TaskDomain, TaskHashes, TaskLanguage, TaskProvenance, TaskSplit,
};
use serde_json::json;

/// Generates 24 held-out Structured Output tasks focused on OpenAPI endpoint & SARIF security finding extraction.
pub fn generate_openapi_structured_tasks() -> Vec<TaskBundle> {
    let endpoints = [
        (
            "v2_tokens_issue",
            "/v2/tokens/issue",
            "POST",
            "mtls_client_cert",
            120,
            false,
        ),
        (
            "v2_bundles_seal",
            "/v2/bundles/seal",
            "POST",
            "ed25519_sig",
            30,
            false,
        ),
        (
            "v1_legacy_eval",
            "/v1/eval/submit",
            "POST",
            "hmac_sha256",
            15,
            true,
        ),
        (
            "v2_audit_export",
            "/v2/audit/export",
            "GET",
            "bearer_jwt",
            60,
            false,
        ),
        (
            "v2_workers_lease",
            "/v2/workers/lease",
            "PUT",
            "mtls_client_cert",
            240,
            false,
        ),
        (
            "v1_health_dump",
            "/v1/debug/heap",
            "GET",
            "admin_mfa",
            5,
            true,
        ),
        (
            "v2_replay_task",
            "/v2/campaigns/replay",
            "POST",
            "bearer_jwt",
            45,
            false,
        ),
        (
            "v2_gates_check",
            "/v2/campaigns/gates",
            "GET",
            "bearer_jwt",
            90,
            false,
        ),
    ];

    let mut out = Vec::with_capacity(24);
    for i in 0..24usize {
        let (slug, path_tpl, method, auth_scheme, rpm_base, deprecated) =
            endpoints[i % endpoints.len()];
        let cohort = i / endpoints.len() + 1;
        let op_id = format!("{slug}_c{cohort}");
        let rpm = rpm_base + (cohort * 10);
        let task_id = format!("struct-oapi-{:03}-{}", i + 1, slug);

        let schema = json!({
            "type": "object",
            "additionalProperties": false,
            "required": ["operation_id", "route_path", "http_method", "auth_scheme", "rate_limit_rpm", "deprecated"],
            "properties": {
                "operation_id": { "type": "string" },
                "route_path": { "type": "string" },
                "http_method": { "type": "string" },
                "auth_scheme": { "type": "string" },
                "rate_limit_rpm": { "type": "integer", "minimum": 1 },
                "deprecated": { "type": "boolean" }
            }
        });

        let expected = json!({
            "operation_id": op_id,
            "route_path": path_tpl,
            "http_method": method,
            "auth_scheme": auth_scheme,
            "rate_limit_rpm": rpm,
            "deprecated": deprecated
        });

        let spec_yaml = format!(
            "openapi: 3.1.0\npaths:\n  {path_tpl}:\n    {method}:\n      operationId: {op_id}\n      x-auth-scheme: {auth_scheme}\n      x-rate-limit-rpm: {rpm}\n      deprecated: {deprecated}\n"
        );

        let wrong_missing_auth = json!({
            "operation_id": op_id,
            "route_path": path_tpl,
            "http_method": method,
            "rate_limit_rpm": rpm,
            "deprecated": deprecated
        });

        let mut bundle = TaskBundle {
            schema_version: "bo.task.v1".to_string(),
            task_id: task_id.clone(),
            domain: TaskDomain::StructuredOutput,
            language: TaskLanguage::Json,
            split: TaskSplit::HeldOut,
            grader_revision: "schema-oapi-v1.0".to_string(),
            pass_definition: PassDefinition::JsonSchemaExactMatch,
            resource_policy: ResourcePolicy::default(),
            displayed_input: DisplayedInput {
                title: format!("OpenAPI Route Contract Extraction [{task_id}]"),
                prompt: format!(
                    "Extract the OpenAPI compliance record strictly as JSON matching the schema without markdown fences:\n\n```yaml\n{spec_yaml}```"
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
                    case_id: format!("{task_id}-missing-field"),
                    kind: "vacuous_schema".to_string(),
                    description: "Omits required auth_scheme field".to_string(),
                    candidate_payload: wrong_missing_auth.to_string(),
                }],
            },
            oracle_spec: OracleSpec {
                solution_files: vec![],
                unified_patch: None,
                text_response: Some(expected.to_string()),
                rationale: "Parses operationId, route path, HTTP method, x-auth-scheme, x-rate-limit-rpm, and deprecated flag.".to_string(),
            },
            provenance: TaskProvenance {
                author: "bench-observatory-systems".to_string(),
                license: "MIT".to_string(),
                created_utc: "2026-06-07T00:00:00Z".to_string(),
                source_kind: "synthetic_openapi_schema".to_string(),
                rights_cleared: true,
                paired_group_id: Some(format!("grp-oapi-{slug}")),
                restrictions: vec![],
            },
            tags: vec!["openapi".to_string(), slug.to_string()],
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
