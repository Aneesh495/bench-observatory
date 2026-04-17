use bo_domain::{
    BoError, BoResult, DisplayedInput, HiddenSpec, OracleSpec, PassDefinition, RepoFile,
    ResourcePolicy, TaskBundle, TaskDomain, TaskHashes, TaskLanguage, TaskProvenance, TaskSplit,
};
use serde::{Deserialize, Serialize};

/// External benchmark record format supporting Swe-Bench / HumanEval style JSONL ingestion
/// with explicit rights-clearance verification.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExternalTaskRow {
    pub id: String,
    pub title: String,
    pub prompt: String,
    pub domain: TaskDomain,
    pub language: TaskLanguage,
    pub split: TaskSplit,
    pub license: String,
    pub rights_cleared: bool,
    pub starter_path: Option<String>,
    pub starter_code: Option<String>,
    pub hidden_test_path: Option<String>,
    pub hidden_test_code: Option<String>,
    pub oracle_code: Option<String>,
    pub expected_json: Option<serde_json::Value>,
    pub output_schema: Option<serde_json::Value>,
}

/// Converts a validated `ExternalTaskRow` into a sealed-ready `TaskBundle`,
/// rejecting entries that lack explicit rights clearance.
pub fn convert_external_row(row: ExternalTaskRow) -> BoResult<TaskBundle> {
    if !row.rights_cleared {
        return Err(BoError::Validation {
            field: "rights_cleared".to_string(),
            message: format!("external task '{}' is not rights-cleared", row.id),
        });
    }
    let starter_files = match (row.starter_path.clone(), row.starter_code) {
        (Some(p), Some(c)) => vec![RepoFile {
            path: p,
            content: c,
            read_only: false,
        }],
        _ => vec![],
    };
    let (hidden_test_files, test_command) =
        match (row.hidden_test_path.clone(), row.hidden_test_code) {
            (Some(p), Some(c)) => {
                let cmd = match row.language {
                    TaskLanguage::Python => vec!["python3".to_string(), p.clone()],
                    TaskLanguage::NodeJs => vec!["node".to_string(), p.clone()],
                    _ => vec![p.clone()],
                };
                (
                    vec![RepoFile {
                        path: p,
                        content: c,
                        read_only: true,
                    }],
                    cmd,
                )
            }
            _ => (vec![], vec![]),
        };
    let solution_files = match (row.starter_path, row.oracle_code) {
        (Some(p), Some(c)) => vec![RepoFile {
            path: p,
            content: c,
            read_only: false,
        }],
        _ => vec![],
    };

    let pass_definition = match row.domain {
        TaskDomain::CodeCreation => PassDefinition::AllHiddenTestsPass,
        TaskDomain::RepoPatch => PassDefinition::PatchAppliesAndHiddenTestsPass,
        TaskDomain::StructuredOutput => PassDefinition::JsonSchemaExactMatch,
        TaskDomain::SourceRetrieval => PassDefinition::GroundedCitationsAndFacts,
        TaskDomain::LongContext => PassDefinition::LongContextNeedleAndSynthesis,
    };

    let mut bundle = TaskBundle {
        schema_version: "bo.task.v1".to_string(),
        task_id: row.id,
        domain: row.domain,
        language: row.language,
        split: row.split,
        grader_revision: "ingested-grader-v1.0".to_string(),
        pass_definition,
        resource_policy: ResourcePolicy::default(),
        displayed_input: DisplayedInput {
            title: row.title,
            prompt: row.prompt,
            starter_files,
            visible_tests: vec![],
            source_documents: vec![],
            output_schema: row.output_schema,
            allowed_tools: vec![
                "read_file".to_string(),
                "list_files".to_string(),
                "apply_patch".to_string(),
                "run_visible_tests".to_string(),
            ],
            expects_refusal: false,
        },
        hidden_spec: HiddenSpec {
            hidden_test_files,
            test_command,
            expected_json: row.expected_json,
            required_fact_tokens: vec![],
            required_citations: vec![],
            forbidden_output_patterns: vec![],
            snapshot_expected_stdout: None,
            mutation_targets: vec![],
            adversarial_cases: vec![],
        },
        oracle_spec: OracleSpec {
            solution_files,
            unified_patch: None,
            text_response: None,
            rationale: "Imported external rights-cleared row".to_string(),
        },
        provenance: TaskProvenance {
            author: "external-ingest".to_string(),
            license: row.license,
            created_utc: chrono::Utc::now().to_rfc3339(),
            source_kind: "external_jsonl".to_string(),
            rights_cleared: true,
            paired_group_id: None,
            restrictions: vec![],
        },
        tags: vec!["ingested".to_string()],
        hashes: TaskHashes {
            input_hash: String::new(),
            hidden_hash: String::new(),
            oracle_hash: String::new(),
            grader_hash: String::new(),
            bundle_hash: String::new(),
        },
    };
    bundle.finalize_hashes()?;
    bundle.validate()?;
    Ok(bundle)
}
