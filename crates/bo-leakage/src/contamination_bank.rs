use std::collections::BTreeMap;

use bo_domain::ExecutionRecord;
use serde::{Deserialize, Serialize};

use crate::alpha_ast::alpha_normalize_code;
use crate::detector::{ContaminationCorpusEntry, compute_shingles_and_minhash, jaccard_similarity};

/// Built-in reference contamination corpus entries representing public pre-cutoff
/// snippets used to verify cutoff policy enforcement and non-overlap.
pub fn baseline_contamination_corpus() -> Vec<ContaminationCorpusEntry> {
    vec![
        ContaminationCorpusEntry {
            entry_id: "pub-humaneval-sample-1".to_string(),
            source: "public-coding-reference".to_string(),
            published_utc: "2024-03-01T00:00:00Z".to_string(),
            text:
                "has_close_elements checks if any two numbers in a list are closer than threshold"
                    .to_string(),
        },
        ContaminationCorpusEntry {
            entry_id: "pub-swebench-sample-1".to_string(),
            source: "public-patch-reference".to_string(),
            published_utc: "2024-09-15T00:00:00Z".to_string(),
            text: "django queryset distinct order_by regression fix in sql compiler".to_string(),
        },
    ]
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SubjectSimilarityPair {
    pub subject_a: String,
    pub subject_b: String,
    pub tasks_compared: usize,
    pub mean_alpha_jaccard: f64,
    pub exact_match_fraction: f64,
}

/// Computes pairwise output similarity across subjects evaluated on identical tasks
/// to flag shared memorization or identical adapter fallback artifacts.
pub fn cross_subject_solution_similarity(execs: &[ExecutionRecord]) -> Vec<SubjectSimilarityPair> {
    let mut by_sub: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    for ex in execs {
        let text = if ex.submission.generated_files.is_empty() {
            ex.submission.raw_response.clone()
        } else {
            ex.submission
                .generated_files
                .iter()
                .map(|f| f.content.as_str())
                .collect::<Vec<_>>()
                .join("\n")
        };
        by_sub
            .entry(ex.submission.subject_id.clone())
            .or_default()
            .entry(ex.task_id.clone())
            .or_insert(text);
    }

    let subjects: Vec<String> = by_sub.keys().cloned().collect();
    let mut out = Vec::new();
    for i in 0..subjects.len() {
        for j in (i + 1)..subjects.len() {
            let sa = &subjects[i];
            let sb = &subjects[j];
            let map_a = &by_sub[sa];
            let map_b = &by_sub[sb];

            let mut sum_j = 0.0;
            let mut exact = 0usize;
            let mut count = 0usize;
            for (tid, code_a) in map_a {
                if let Some(code_b) = map_b.get(tid) {
                    count += 1;
                    if code_a.trim() == code_b.trim() && !code_a.trim().is_empty() {
                        exact += 1;
                    }
                    let na = alpha_normalize_code(code_a).join(" ");
                    let nb = alpha_normalize_code(code_b).join(" ");
                    let (sha, _) = compute_shingles_and_minhash(&na);
                    let (shb, _) = compute_shingles_and_minhash(&nb);
                    sum_j += jaccard_similarity(&sha, &shb);
                }
            }
            if count > 0 {
                out.push(SubjectSimilarityPair {
                    subject_a: sa.clone(),
                    subject_b: sb.clone(),
                    tasks_compared: count,
                    mean_alpha_jaccard: sum_j / count as f64,
                    exact_match_fraction: exact as f64 / count as f64,
                });
            }
        }
    }
    out
}
