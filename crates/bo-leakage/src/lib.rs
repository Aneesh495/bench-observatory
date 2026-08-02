pub mod alpha_ast;
pub mod contamination_bank;
pub mod cross_split_audit;
pub mod detector;
pub mod lsh_index;
pub mod ngram_contamination;

pub use alpha_ast::{CommonSolutionMatch, alpha_normalize_code, check_common_solution_similarity};
pub use contamination_bank::{
    SubjectSimilarityPair, baseline_contamination_corpus, cross_subject_solution_similarity,
};
pub use cross_split_audit::{DomainSplitCount, SplitParityReport, audit_cross_split_balance};
pub use detector::{
    ContaminationCorpusEntry, ShingleFingerprint, audit_suite_leakage,
    compute_shingles_and_minhash, jaccard_similarity, normalize_tokens, solution_similarity,
};
pub use lsh_index::{LshCandidatePair, LshLeakageIndex};
pub use ngram_contamination::{
    ContainmentAttributionReport, OverlapSpan, compute_ngram_containment, scan_containment_matrix,
};

#[cfg(test)]
mod tests {
    use super::*;
    use bo_domain::{
        DisplayedInput, HiddenSpec, OracleSpec, PassDefinition, ResourcePolicy, TaskBundle,
        TaskDomain, TaskHashes, TaskLanguage, TaskProvenance, TaskSplit,
    };

    fn sample_task(id: &str, split: TaskSplit, prompt: &str) -> TaskBundle {
        let mut b = TaskBundle {
            schema_version: "bo.task.v1".into(),
            task_id: id.into(),
            domain: TaskDomain::CodeCreation,
            language: TaskLanguage::Python,
            split,
            grader_revision: "v1".into(),
            pass_definition: PassDefinition::AllHiddenTestsPass,
            resource_policy: ResourcePolicy::default(),
            displayed_input: DisplayedInput {
                title: id.into(),
                prompt: prompt.into(),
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
                text_response: Some(format!("answer for {id}")),
                rationale: "test".into(),
            },
            provenance: TaskProvenance {
                author: "test".into(),
                license: "MIT".into(),
                created_utc: "2026-05-01T00:00:00Z".into(),
                source_kind: "synthetic".into(),
                rights_cleared: true,
                paired_group_id: None,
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
        b.finalize_hashes().unwrap();
        b
    }

    #[test]
    fn detects_held_out_leak_and_cutoff_violation() {
        let t_dev = sample_task(
            "dev-1",
            TaskSplit::Dev,
            "implement topological sorting with lexicographic heap tie breaking and cycle rejection",
        );
        let t_held = sample_task(
            "held-1",
            TaskSplit::HeldOut,
            "implement topological sorting with lexicographic heap tie breaking and cycle rejection",
        );
        let corpus = vec![ContaminationCorpusEntry {
            entry_id: "ext-99".into(),
            source: "public-dump".into(),
            published_utc: "2026-09-01T00:00:00Z".into(),
            text: "unrelated post after cutoff date".into(),
        }];
        let report = audit_suite_leakage(
            "test-suite",
            &[t_dev, t_held],
            &corpus,
            "2026-06-01T00:00:00Z",
        )
        .unwrap();
        assert!(!report.passed);
        assert!(report.exact_duplicates >= 1);
        assert_eq!(report.cutoff_violations, 1);
    }

    #[test]
    fn alpha_normalized_similarity_catches_renamed_solutions() {
        let orig = "def solve(items, limit):\n    total = 0\n    for x in items:\n        if x <= limit:\n            total += x\n    return total\n";
        let renamed = "def compute(arr, cap):\n    acc = 0\n    for val in arr:\n        if val <= cap:\n            acc += val\n    return acc\n";
        let matches = check_common_solution_similarity(renamed, &[("ref-1", orig)], 0.80);
        assert!(matches[0].alpha_structural_jaccard > 0.90);
        assert!(matches[0].flagged_memorized);
    }

    #[test]
    fn lsh_index_detects_identical_and_near_duplicate_pairs() {
        let a = sample_task(
            "t1",
            TaskSplit::Dev,
            "parse csv line with doubled quote escaping and commas",
        );
        let b = sample_task(
            "t2",
            TaskSplit::HeldOut,
            "parse csv line with doubled quote escaping and commas",
        );
        let c = sample_task(
            "t3",
            TaskSplit::HeldOut,
            "compute dijkstra shortest path with lexicographic tie break",
        );
        let idx = LshLeakageIndex::build(&[a, b, c]).unwrap();
        let pairs = idx.find_similar_pairs(0.70);
        assert_eq!(pairs.len(), 1);
        assert_eq!(pairs[0].task_a, "t1");
        assert_eq!(pairs[0].task_b, "t2");
    }
}
