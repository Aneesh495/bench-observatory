use std::collections::{BTreeMap, BTreeSet};

use bo_domain::{TaskBundle, TaskDomain, TaskSplit};
use serde::{Deserialize, Serialize};

/// Per-domain count comparing development smoke split vs sealed held-out evaluation split.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DomainSplitCount {
    pub domain: TaskDomain,
    pub dev_count: usize,
    pub held_out_count: usize,
    pub held_out_share: f64,
}

/// Cross-split balance, provenance license audit, and paired-group separation summary.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SplitParityReport {
    pub total_tasks: usize,
    pub dev_tasks: usize,
    pub held_out_tasks: usize,
    pub unique_paired_groups_dev: usize,
    pub unique_paired_groups_held_out: usize,
    pub shared_paired_groups_across_splits: usize,
    pub all_rights_cleared: bool,
    pub domain_shannon_entropy: f64,
    pub domains: Vec<DomainSplitCount>,
}

/// Computes domain distribution balance, rights clearance, and paired-group isolation
/// across `dev` and `held_out` splits.
pub fn audit_cross_split_balance(tasks: &[TaskBundle]) -> SplitParityReport {
    let mut dev_total = 0usize;
    let mut held_total = 0usize;
    let mut dev_groups = BTreeSet::new();
    let mut held_groups = BTreeSet::new();
    let mut dev_doms: BTreeMap<TaskDomain, usize> = BTreeMap::new();
    let mut held_doms: BTreeMap<TaskDomain, usize> = BTreeMap::new();
    let mut all_cleared = true;

    for t in tasks {
        if !t.provenance.rights_cleared {
            all_cleared = false;
        }
        match t.split {
            TaskSplit::Dev => {
                dev_total += 1;
                *dev_doms.entry(t.domain).or_insert(0) += 1;
                if let Some(g) = &t.provenance.paired_group_id {
                    dev_groups.insert(g.clone());
                }
            }
            TaskSplit::HeldOut => {
                held_total += 1;
                *held_doms.entry(t.domain).or_insert(0) += 1;
                if let Some(g) = &t.provenance.paired_group_id {
                    held_groups.insert(g.clone());
                }
            }
        }
    }

    let shared_groups = dev_groups.intersection(&held_groups).count();
    let all_domains = [
        TaskDomain::CodeCreation,
        TaskDomain::RepoPatch,
        TaskDomain::StructuredOutput,
        TaskDomain::SourceRetrieval,
        TaskDomain::LongContext,
    ];

    let mut dom_rows = Vec::with_capacity(all_domains.len());
    let mut entropy = 0.0f64;
    for d in all_domains {
        let dc = dev_doms.get(&d).copied().unwrap_or(0);
        let hc = held_doms.get(&d).copied().unwrap_or(0);
        let share = if held_total == 0 {
            0.0
        } else {
            hc as f64 / held_total as f64
        };
        if share > 0.0 {
            entropy -= share * share.log2();
        }
        dom_rows.push(DomainSplitCount {
            domain: d,
            dev_count: dc,
            held_out_count: hc,
            held_out_share: share,
        });
    }

    SplitParityReport {
        total_tasks: tasks.len(),
        dev_tasks: dev_total,
        held_out_tasks: held_total,
        unique_paired_groups_dev: dev_groups.len(),
        unique_paired_groups_held_out: held_groups.len(),
        shared_paired_groups_across_splits: shared_groups,
        all_rights_cleared: all_cleared,
        domain_shannon_entropy: entropy,
        domains: dom_rows,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bo_domain::{
        DisplayedInput, HiddenSpec, OracleSpec, PassDefinition, ResourcePolicy, TaskHashes,
        TaskLanguage, TaskProvenance,
    };

    fn mk(id: &str, split: TaskSplit, dom: TaskDomain, grp: &str) -> TaskBundle {
        let mut b = TaskBundle {
            schema_version: "bo.task.v1".into(),
            task_id: id.into(),
            domain: dom,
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
                created_utc: "2026-06-01T00:00:00Z".into(),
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
    fn computes_entropy_and_detects_disjoint_groups() {
        let tasks = vec![
            mk("t1", TaskSplit::Dev, TaskDomain::CodeCreation, "grp-dev"),
            mk("t2", TaskSplit::HeldOut, TaskDomain::RepoPatch, "grp-h1"),
            mk(
                "t3",
                TaskSplit::HeldOut,
                TaskDomain::SourceRetrieval,
                "grp-h2",
            ),
        ];
        let rep = audit_cross_split_balance(&tasks);
        assert_eq!(rep.shared_paired_groups_across_splits, 0);
        assert!(rep.all_rights_cleared);
        assert!(rep.domain_shannon_entropy > 0.9);
    }
}
