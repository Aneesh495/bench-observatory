use std::collections::BTreeSet;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::error::{BoError, BoResult};
use crate::task::{SealedSuiteManifest, TaskBundle, TaskSplit};

/// Policy governing freeze invariants prior to running a held-out evaluation campaign.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SuiteFreezePolicy {
    pub require_sealed_manifest: bool,
    pub min_held_out_tasks: usize,
    pub max_dev_ratio: u32,
    pub require_rights_cleared: bool,
    pub contamination_cutoff_utc: DateTime<Utc>,
}

impl Default for SuiteFreezePolicy {
    fn default() -> Self {
        Self {
            require_sealed_manifest: true,
            min_held_out_tasks: 200,
            max_dev_ratio: 25,
            require_rights_cleared: true,
            contamination_cutoff_utc: DateTime::parse_from_rfc3339("2026-07-01T00:00:00Z")
                .map(|dt| dt.with_timezone(&Utc))
                .unwrap_or_else(|_| Utc::now()),
        }
    }
}

/// Validates a suite catalog and optional sealed manifest against `SuiteFreezePolicy`.
pub fn validate_suite_freeze_policy(
    tasks: &[TaskBundle],
    manifest: Option<&SealedSuiteManifest>,
    policy: &SuiteFreezePolicy,
) -> BoResult<()> {
    if policy.require_sealed_manifest && manifest.is_none() {
        return Err(BoError::Validation {
            field: "sealed_manifest".to_string(),
            message: "suite must be cryptographically sealed before running held-out evaluations"
                .to_string(),
        });
    }

    let mut held_out = 0usize;
    let mut dev = 0usize;
    let mut dev_groups = BTreeSet::new();
    let mut held_groups = BTreeSet::new();

    for t in tasks {
        if policy.require_rights_cleared && !t.provenance.rights_cleared {
            return Err(BoError::Validation {
                field: "rights_cleared".to_string(),
                message: format!("task '{}' is not rights-cleared for evaluation", t.task_id),
            });
        }
        if let Ok(created) = DateTime::parse_from_rfc3339(&t.provenance.created_utc) {
            if created.with_timezone(&Utc) > policy.contamination_cutoff_utc {
                return Err(BoError::Validation {
                    field: "created_utc".to_string(),
                    message: format!(
                        "task '{}' creation timestamp {} exceeds freeze cutoff {}",
                        t.task_id, t.provenance.created_utc, policy.contamination_cutoff_utc
                    ),
                });
            }
        }
        match t.split {
            TaskSplit::Dev => {
                dev += 1;
                if let Some(g) = &t.provenance.paired_group_id {
                    dev_groups.insert(g.clone());
                }
            }
            TaskSplit::HeldOut => {
                held_out += 1;
                if let Some(g) = &t.provenance.paired_group_id {
                    held_groups.insert(g.clone());
                }
            }
        }
    }

    if held_out < policy.min_held_out_tasks {
        return Err(BoError::Validation {
            field: "held_out_tasks".to_string(),
            message: format!(
                "held_out count {held_out} is below required {}",
                policy.min_held_out_tasks
            ),
        });
    }

    let total = dev + held_out;
    if total > 0 && (dev * 100) / total > policy.max_dev_ratio as usize {
        return Err(BoError::Validation {
            field: "dev_ratio".to_string(),
            message: format!(
                "dev share {}% exceeds maximum allowed {}%",
                (dev * 100) / total,
                policy.max_dev_ratio
            ),
        });
    }

    let overlap = dev_groups.intersection(&held_groups).count();
    if overlap > 0 {
        return Err(BoError::Validation {
            field: "paired_group_id".to_string(),
            message: format!("{overlap} paired task groups cross dev/held_out split boundary"),
        });
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::ResourcePolicy;
    use crate::task::{
        DisplayedInput, HiddenSpec, OracleSpec, PassDefinition, TaskDomain, TaskHashes,
        TaskLanguage, TaskProvenance,
    };

    fn task(id: &str, split: TaskSplit, grp: &str) -> TaskBundle {
        let mut b = TaskBundle {
            schema_version: "bo.task.v1".into(),
            task_id: id.into(),
            domain: TaskDomain::CodeCreation,
            language: TaskLanguage::Python,
            split,
            grader_revision: "g1".into(),
            pass_definition: PassDefinition::AllHiddenTestsPass,
            resource_policy: ResourcePolicy::default(),
            displayed_input: DisplayedInput {
                title: id.into(),
                prompt: id.into(),
                starter_files: vec![],
                visible_tests: vec![],
                source_documents: vec![],
                output_schema: None,
                allowed_tools: vec![],
                expects_refusal: false,
            },
            hidden_spec: HiddenSpec {
                hidden_test_files: vec![],
                test_command: vec![],
                expected_json: None,
                required_fact_tokens: vec![],
                required_citations: vec![],
                forbidden_output_patterns: vec![],
                snapshot_expected_stdout: None,
                mutation_targets: vec![],
                adversarial_cases: vec![],
            },
            oracle_spec: OracleSpec {
                solution_files: vec![],
                unified_patch: None,
                text_response: None,
                rationale: "ok".into(),
            },
            provenance: TaskProvenance {
                author: "test".into(),
                license: "MIT".into(),
                created_utc: "2026-05-01T00:00:00Z".into(),
                source_kind: "test".into(),
                rights_cleared: true,
                paired_group_id: Some(grp.into()),
                restrictions: vec![],
            },
            tags: vec![],
            hashes: TaskHashes {
                input_hash: String::new(),
                hidden_hash: String::new(),
                oracle_hash: String::new(),
                grader_hash: String::new(),
                bundle_hash: String::new(),
            },
        };
        let _ = b.finalize_hashes();
        b
    }

    #[test]
    fn rejects_cross_split_group_overlap_and_excessive_dev_ratio() {
        let pol = SuiteFreezePolicy {
            require_sealed_manifest: false,
            min_held_out_tasks: 2,
            max_dev_ratio: 50,
            ..SuiteFreezePolicy::default()
        };
        let bad = vec![
            task("d1", TaskSplit::Dev, "shared"),
            task("h1", TaskSplit::HeldOut, "shared"),
            task("h2", TaskSplit::HeldOut, "ok"),
        ];
        assert!(validate_suite_freeze_policy(&bad, None, &pol).is_err());

        let good = vec![
            task("d1", TaskSplit::Dev, "dev-g"),
            task("h1", TaskSplit::HeldOut, "h1-g"),
            task("h2", TaskSplit::HeldOut, "h2-g"),
        ];
        assert!(validate_suite_freeze_policy(&good, None, &pol).is_ok());
    }
}
