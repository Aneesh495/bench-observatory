use bo_domain::{
    AdversarialCase, DisplayedInput, HiddenSpec, OracleSpec, PassDefinition, ResourcePolicy,
    TaskBundle, TaskDomain, TaskHashes, TaskLanguage, TaskProvenance, TaskSplit,
};
use serde_json::json;

/// Generates 24 held-out SARIF v2.1 security finding extraction tasks in `StructuredOutput`.
pub fn generate_sarif_structured_tasks() -> Vec<TaskBundle> {
    let rules = [
        (
            "BO-SEC-101",
            "error",
            "src/auth/verify.rs",
            42,
            "CWE-347",
            true,
        ),
        (
            "BO-SEC-108",
            "warning",
            "src/http/headers.js",
            19,
            "CWE-113",
            false,
        ),
        (
            "BO-SEC-114",
            "error",
            "src/sandbox/exec.py",
            87,
            "CWE-78",
            true,
        ),
        (
            "BO-SEC-122",
            "note",
            "src/cache/key.rs",
            115,
            "CWE-328",
            false,
        ),
        (
            "BO-SEC-131",
            "error",
            "src/archive/tar.py",
            63,
            "CWE-22",
            true,
        ),
        (
            "BO-SEC-144",
            "warning",
            "src/db/query.js",
            210,
            "CWE-89",
            true,
        ),
        (
            "BO-SEC-157",
            "error",
            "src/xml/parse.py",
            33,
            "CWE-611",
            true,
        ),
        (
            "BO-SEC-169",
            "warning",
            "src/net/fetch.rs",
            14,
            "CWE-918",
            false,
        ),
    ];

    let mut out = Vec::with_capacity(24);
    for i in 0..24usize {
        let (rule_id, level, file_path, base_line, cwe, autofix) = rules[i % rules.len()];
        let cohort = i / rules.len() + 1;
        let line_no = base_line + cohort * 3;
        let sarif_rule = format!("{rule_id}-R{cohort}");
        let task_id = format!("struct-sarif-{:03}-{}", i + 1, rule_id.to_lowercase());

        let schema = json!({
            "type": "object",
            "additionalProperties": false,
            "required": ["rule_id", "severity_level", "artifact_uri", "start_line", "cwe_id", "autofix_available"],
            "properties": {
                "rule_id": { "type": "string" },
                "severity_level": { "type": "string", "enum": ["error", "warning", "note"] },
                "artifact_uri": { "type": "string" },
                "start_line": { "type": "integer", "minimum": 1 },
                "cwe_id": { "type": "string" },
                "autofix_available": { "type": "boolean" }
            }
        });

        let expected = json!({
            "rule_id": sarif_rule,
            "severity_level": level,
            "artifact_uri": file_path,
            "start_line": line_no,
            "cwe_id": cwe,
            "autofix_available": autofix
        });

        let report_txt = format!(
            "[SARIF-v2.1.0] ruleId={sarif_rule} level={level} uri={file_path} startLine={line_no} cwe={cwe} autofixAvailable={autofix}"
        );

        let wrong_stub = json!({
            "rule_id": sarif_rule,
            "severity_level": level,
            "artifact_uri": file_path
        });

        let mut bundle = TaskBundle {
            schema_version: "bo.task.v1".to_string(),
            task_id: task_id.clone(),
            domain: TaskDomain::StructuredOutput,
            language: TaskLanguage::Json,
            split: TaskSplit::HeldOut,
            grader_revision: "schema-sarif-v1.0".to_string(),
            pass_definition: PassDefinition::JsonSchemaExactMatch,
            resource_policy: ResourcePolicy::default(),
            displayed_input: DisplayedInput {
                title: format!("SARIF Security Finding Normalization [{task_id}]"),
                prompt: format!(
                    "Convert this SARIF finding line strictly into JSON matching the output schema without fences:\n\n{report_txt}"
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
                    case_id: format!("{task_id}-incomplete"),
                    kind: "vacuous_schema".to_string(),
                    description: "Omits line number, CWE, and autofix boolean".to_string(),
                    candidate_payload: wrong_stub.to_string(),
                }],
            },
            oracle_spec: OracleSpec {
                solution_files: vec![],
                unified_patch: None,
                text_response: Some(expected.to_string()),
                rationale:
                    "Normalizes SARIF v2.1 ruleId, severity, URI, startLine, CWE, and autofix flag."
                        .to_string(),
            },
            provenance: TaskProvenance {
                author: "bench-observatory-compilers".to_string(),
                license: "MIT".to_string(),
                created_utc: "2026-06-16T00:00:00Z".to_string(),
                source_kind: "synthetic_sarif_schema".to_string(),
                rights_cleared: true,
                paired_group_id: Some(format!("grp-sarif-{rule_id}")),
                restrictions: vec![],
            },
            tags: vec!["sarif".to_string(), rule_id.to_string()],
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
