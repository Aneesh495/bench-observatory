use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::task::{TaskBundle, TaskDomain, TaskLanguage};

/// Normalized capability index entry built from frozen task tags, domain, and runtime.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SuiteTagSummary {
    pub total_tasks: usize,
    pub distinct_tags: Vec<String>,
    pub runtime_counts: Vec<(String, usize)>,
    pub domain_counts: Vec<(TaskDomain, usize)>,
}

/// Normalizes raw tag strings (lowercase, trimmed, hyphen-joined) for deterministic grouping.
pub fn normalize_capability_tag(raw: &str) -> String {
    raw.trim()
        .to_lowercase()
        .replace([' ', '_'], "-")
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect()
}

/// Summarizes normalized capability tags, runtime languages, and domains across `tasks`.
pub fn summarize_suite_tags(tasks: &[TaskBundle]) -> SuiteTagSummary {
    let mut tags = BTreeSet::new();
    let mut py = 0usize;
    let mut js = 0usize;
    let mut rs = 0usize;
    let mut sh = 0usize;
    let mut js_json = 0usize;
    let mut txt = 0usize;

    let mut code = 0usize;
    let mut patch = 0usize;
    let mut struc = 0usize;
    let mut ret = 0usize;
    let mut lc = 0usize;

    for t in tasks {
        for tag in &t.tags {
            let norm = normalize_capability_tag(tag);
            if !norm.is_empty() {
                tags.insert(norm);
            }
        }
        match t.language {
            TaskLanguage::Python => py += 1,
            TaskLanguage::NodeJs => js += 1,
            TaskLanguage::Rust => rs += 1,
            TaskLanguage::Bash => sh += 1,
            TaskLanguage::Json => js_json += 1,
            TaskLanguage::PlainText => txt += 1,
        }
        match t.domain {
            TaskDomain::CodeCreation => code += 1,
            TaskDomain::RepoPatch => patch += 1,
            TaskDomain::StructuredOutput => struc += 1,
            TaskDomain::SourceRetrieval => ret += 1,
            TaskDomain::LongContext => lc += 1,
        }
    }

    SuiteTagSummary {
        total_tasks: tasks.len(),
        distinct_tags: tags.into_iter().collect(),
        runtime_counts: vec![
            ("python".to_string(), py),
            ("nodejs".to_string(), js),
            ("rust".to_string(), rs),
            ("bash".to_string(), sh),
            ("json".to_string(), js_json),
            ("plaintext".to_string(), txt),
        ],
        domain_counts: vec![
            (TaskDomain::CodeCreation, code),
            (TaskDomain::RepoPatch, patch),
            (TaskDomain::StructuredOutput, struc),
            (TaskDomain::SourceRetrieval, ret),
            (TaskDomain::LongContext, lc),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_mixed_case_underscore_and_whitespace_tags() {
        assert_eq!(
            normalize_capability_tag(" Async_Scheduler v2! "),
            "async-scheduler-v2"
        );
    }
}
