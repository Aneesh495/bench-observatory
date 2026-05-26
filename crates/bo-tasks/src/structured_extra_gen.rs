use bo_domain::{
    AdversarialCase, DisplayedInput, HiddenSpec, OracleSpec, PassDefinition, ResourcePolicy,
    TaskBundle, TaskDomain, TaskHashes, TaskLanguage, TaskProvenance, TaskSplit,
};
use serde_json::json;

/// Generates 24 held-out Structured Output tasks focused on SQL DDL & SBOM compliance extraction.
pub fn generate_extra_structured_tasks() -> Vec<TaskBundle> {
    let tables = [
        (
            "audit_events",
            "event_id",
            "uuid",
            "tenant_id",
            "bigint",
            90,
        ),
        (
            "session_tokens",
            "token_hash",
            "text",
            "user_id",
            "uuid",
            30,
        ),
        (
            "artifact_blobs",
            "digest_sha256",
            "text",
            "suite_id",
            "varchar",
            365,
        ),
        (
            "billing_entries",
            "ledger_seq",
            "bigint",
            "account_id",
            "uuid",
            730,
        ),
        (
            "webhook_deliveries",
            "delivery_id",
            "uuid",
            "endpoint_id",
            "bigint",
            14,
        ),
        (
            "policy_revisions",
            "rev_id",
            "integer",
            "bundle_id",
            "text",
            180,
        ),
        (
            "worker_leases",
            "lease_key",
            "text",
            "holder_id",
            "varchar",
            7,
        ),
        (
            "metric_buckets",
            "bucket_ts",
            "bigint",
            "metric_name",
            "text",
            60,
        ),
    ];

    let mut out = Vec::with_capacity(24);
    for i in 0..24usize {
        let (tbl, pk, pk_t, fk, fk_t, ret_days) = tables[i % tables.len()];
        let cohort = i / tables.len() + 1;
        let table_name = format!("{tbl}_v{cohort}");
        let nullable_fk = i % 2 == 1;
        let task_id = format!("struct-ext-{:03}-ddl-{}", i + 1, tbl);

        let schema = json!({
            "type": "object",
            "additionalProperties": false,
            "required": ["table_name", "primary_key", "primary_type", "foreign_key", "foreign_type", "foreign_nullable", "retention_days"],
            "properties": {
                "table_name": { "type": "string" },
                "primary_key": { "type": "string" },
                "primary_type": { "type": "string" },
                "foreign_key": { "type": "string" },
                "foreign_type": { "type": "string" },
                "foreign_nullable": { "type": "boolean" },
                "retention_days": { "type": "integer", "minimum": 1 }
            }
        });

        let expected = json!({
            "table_name": table_name,
            "primary_key": pk,
            "primary_type": pk_t,
            "foreign_key": fk,
            "foreign_type": fk_t,
            "foreign_nullable": nullable_fk,
            "retention_days": ret_days + cohort * 5
        });

        let prompt = format!(
            "Extract the canonical SQL DDL schema metadata as a single JSON object conforming strictly to the attached JSON Schema.\n\n\
            CREATE TABLE {table_name} (\n  \
              {pk} {pk_t} PRIMARY KEY,\n  \
              {fk} {fk_t} {null_clause}\n\
            ) WITH (retention_days = {r});\n\
            Return ONLY raw JSON with no markdown fences.",
            null_clause = if nullable_fk { "NULL" } else { "NOT NULL" },
            r = ret_days + cohort * 5
        );

        let mut bundle = TaskBundle {
            schema_version: "bo.task.v1".to_string(),
            task_id,
            domain: TaskDomain::StructuredOutput,
            language: TaskLanguage::Json,
            split: TaskSplit::HeldOut,
            grader_revision: "schema-grader-v1.1".to_string(),
            pass_definition: PassDefinition::JsonSchemaExactMatch,
            resource_policy: ResourcePolicy::default(),
            displayed_input: DisplayedInput {
                title: format!("SQL DDL Schema Extraction: {table_name}"),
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
                    case_id: format!("ddl-wrong-{i}"),
                    kind: "known_wrong".to_string(),
                    description: "Omits foreign_nullable boolean field".to_string(),
                    candidate_payload: json!({"table_name": table_name}).to_string(),
                }],
            },
            oracle_spec: OracleSpec {
                solution_files: vec![],
                unified_patch: None,
                text_response: Some(serde_json::to_string_pretty(&expected).unwrap_or_default()),
                rationale: "Deterministic DDL column & table option extraction.".to_string(),
            },
            provenance: TaskProvenance {
                author: "bench-observatory-core".to_string(),
                license: "MIT".to_string(),
                created_utc: "2026-05-24T00:00:00Z".to_string(),
                source_kind: "synthetic_structured_ext".to_string(),
                rights_cleared: true,
                paired_group_id: Some(format!("grp-ddl-{tbl}")),
                restrictions: vec![],
            },
            tags: vec!["structured-output".to_string(), "sql-ddl".to_string()],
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
