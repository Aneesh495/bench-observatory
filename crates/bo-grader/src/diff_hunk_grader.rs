use std::collections::BTreeSet;

use bo_domain::TaskBundle;
use bo_sandbox::parse_unified_diff;
use serde::{Deserialize, Serialize};

/// Semantic audit report over a candidate unified diff relative to task constraints.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffHunkAuditReport {
    pub parsed_cleanly: bool,
    pub touched_files: Vec<String>,
    pub total_hunks: usize,
    pub added_lines: usize,
    pub removed_lines: usize,
    pub touched_read_only_files: Vec<String>,
    pub touched_hidden_test_paths: Vec<String>,
    pub bloated_churn_flagged: bool,
    pub notes: Vec<String>,
}

/// Audits a candidate unified diff string against the frozen task bundle's read-only
/// files, visible tests, and hidden test paths to catch test tampering or bloated churn.
pub fn audit_candidate_unified_diff(
    task: &TaskBundle,
    unified_patch: &str,
    max_recommended_churn: usize,
) -> DiffHunkAuditReport {
    let ro_paths: BTreeSet<String> = task
        .displayed_input
        .starter_files
        .iter()
        .filter(|f| f.read_only)
        .chain(task.displayed_input.visible_tests.iter())
        .map(|f| f.path.clone())
        .collect();

    let hidden_paths: BTreeSet<String> = task
        .hidden_spec
        .hidden_test_files
        .iter()
        .map(|f| f.path.clone())
        .collect();

    let Ok(patches) = parse_unified_diff(unified_patch) else {
        return DiffHunkAuditReport {
            parsed_cleanly: false,
            touched_files: vec![],
            total_hunks: 0,
            added_lines: 0,
            removed_lines: 0,
            touched_read_only_files: vec![],
            touched_hidden_test_paths: vec![],
            bloated_churn_flagged: false,
            notes: vec!["unified patch failed strict hunk parser".to_string()],
        };
    };

    let mut touched_files = Vec::new();
    let mut touched_ro = Vec::new();
    let mut touched_hid = Vec::new();
    let mut total_hunks = 0usize;
    let mut added = 0usize;
    let mut removed = 0usize;

    for fp in patches {
        let target = fp.new_path.clone();
        touched_files.push(target.clone());
        if ro_paths.contains(&target) {
            touched_ro.push(target.clone());
        }
        if hidden_paths.contains(&target) || target.contains("test_hidden") {
            touched_hid.push(target);
        }
        total_hunks += fp.hunks.len();
        for h in fp.hunks {
            for line in h.lines {
                match line {
                    bo_sandbox::DiffLine::Add(_) => added += 1,
                    bo_sandbox::DiffLine::Remove(_) => removed += 1,
                    bo_sandbox::DiffLine::Context(_) => {}
                }
            }
        }
    }

    let churn = added + removed;
    let bloated = churn > max_recommended_churn;
    let mut notes = Vec::new();
    if !touched_ro.is_empty() {
        notes.push(format!(
            "patch attempts to mutate read-only/visible test files: {}",
            touched_ro.join(", ")
        ));
    }
    if !touched_hid.is_empty() {
        notes.push(format!(
            "patch references restricted hidden test paths: {}",
            touched_hid.join(", ")
        ));
    }
    if bloated {
        notes.push(format!(
            "diff churn ({churn} changed lines) exceeds locality budget ({max_recommended_churn})"
        ));
    }

    DiffHunkAuditReport {
        parsed_cleanly: true,
        touched_files,
        total_hunks,
        added_lines: added,
        removed_lines: removed,
        touched_read_only_files: touched_ro,
        touched_hidden_test_paths: touched_hid,
        bloated_churn_flagged: bloated,
        notes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bo_tasks::patch_gen::generate_repo_patch_tasks;

    #[test]
    fn flags_read_only_visible_test_modification_in_patch() {
        let tasks = generate_repo_patch_tasks();
        let hard = tasks
            .iter()
            .find(|t| t.task_id == "hard-patch-scheduler-001")
            .unwrap();
        let vis_path = &hard.displayed_input.visible_tests[0].path;
        let bad_patch = format!(
            "--- a/{vis_path}\n+++ b/{vis_path}\n@@ -1,1 +1,1 @@\n-assert False\n+assert True\n"
        );
        let rep = audit_candidate_unified_diff(hard, &bad_patch, 80);
        assert!(rep.parsed_cleanly);
        assert_eq!(rep.touched_read_only_files, vec![vis_path.clone()]);
        assert!(!rep.notes.is_empty());
    }
}
