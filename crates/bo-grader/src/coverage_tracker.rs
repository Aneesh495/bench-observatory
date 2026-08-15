use bo_domain::TaskBundle;
use serde::{Deserialize, Serialize};

/// Heuristic assertion-density and defensive test quality metrics over hidden test suites.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TestAssertionProfile {
    pub task_id: String,
    pub hidden_file_count: usize,
    pub assertion_statements: usize,
    pub exception_checks: usize,
    pub boundary_markers: usize,
    pub density_score: f64,
    pub flags: Vec<String>,
}

/// Inspects a task's hidden tests to estimate assertion density, negative/exception
/// edge coverage, and flag under-tested tasks prior to sealing.
pub fn analyze_hidden_test_density(task: &TaskBundle) -> TestAssertionProfile {
    let mut assertions = 0usize;
    let mut exceptions = 0usize;
    let mut boundary = 0usize;
    let mut total_lines = 0usize;

    for file in &task.hidden_spec.hidden_test_files {
        for raw in file.content.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with("//") {
                continue;
            }
            total_lines += 1;
            if line.contains("assert")
                || line.contains("strictEqual")
                || line.contains("deepStrictEqual")
                || line.starts_with("[ ")
            {
                assertions += 1;
            }
            if line.contains("except ")
                || line.contains("assert.throws")
                || line.contains("is_err()")
                || line.contains("rejects")
            {
                exceptions += 1;
            }
            if line.contains("[]")
                || line.contains("empty")
                || line.contains("None")
                || line.contains("null")
                || line.contains("0")
            {
                boundary += 1;
            }
        }
    }

    let density = if total_lines == 0 {
        if task.hidden_spec.expected_json.is_some()
            || !task.hidden_spec.required_fact_tokens.is_empty()
        {
            1.0
        } else {
            0.0
        }
    } else {
        (assertions + exceptions) as f64 / total_lines as f64
    };

    let mut flags = Vec::new();
    if !task.hidden_spec.hidden_test_files.is_empty() && assertions == 0 {
        flags.push("zero explicit assertions detected in hidden test suite".to_string());
    }

    TestAssertionProfile {
        task_id: task.task_id.clone(),
        hidden_file_count: task.hidden_spec.hidden_test_files.len(),
        assertion_statements: assertions,
        exception_checks: exceptions,
        boundary_markers: boundary,
        density_score: density,
        flags,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bo_tasks::patch_gen::generate_repo_patch_tasks;

    #[test]
    fn analyzes_hard_patch_hidden_test_density_positively() {
        let tasks = generate_repo_patch_tasks();
        let hard = tasks
            .iter()
            .find(|t| t.task_id == "hard-patch-scheduler-001")
            .unwrap();
        let prof = analyze_hidden_test_density(hard);
        assert!(prof.assertion_statements >= 1);
        assert!(prof.flags.is_empty());
    }
}
