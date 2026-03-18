use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::detector::{compute_shingles_and_minhash, jaccard_similarity};

const KEYWORDS: &[&str] = &[
    "def",
    "return",
    "if",
    "elif",
    "else",
    "for",
    "while",
    "in",
    "not",
    "and",
    "or",
    "is",
    "import",
    "from",
    "as",
    "class",
    "try",
    "except",
    "raise",
    "pass",
    "break",
    "continue",
    "true",
    "false",
    "none",
    "null",
    "undefined",
    "function",
    "const",
    "let",
    "var",
    "new",
    "switch",
    "case",
    "default",
    "throw",
    "catch",
    "module",
    "exports",
    "require",
    "fn",
    "pub",
    "struct",
    "impl",
    "match",
    "use",
    "len",
    "range",
    "sorted",
    "min",
    "max",
    "sum",
    "map",
];

/// Alpha-normalizes identifier tokens (`foo`, `bar` -> `v0`, `v1`) while preserving
/// language keywords and structural literals, so variable-renamed code copies remain detectable.
pub fn alpha_normalize_code(source: &str) -> Vec<String> {
    let kw_set: BTreeSet<&str> = KEYWORDS.iter().copied().collect();
    let mut id_map: BTreeMap<String, String> = BTreeMap::new();
    let mut out = Vec::new();
    let mut cur = String::new();

    let flush = |tok: &mut String, out: &mut Vec<String>, id_map: &mut BTreeMap<String, String>| {
        if tok.is_empty() {
            return;
        }
        let s = std::mem::take(tok);
        let low = s.to_ascii_lowercase();
        if kw_set.contains(low.as_str()) {
            out.push(low);
        } else if s.chars().all(|c| c.is_ascii_digit()) {
            out.push("NUM".to_string());
        } else {
            let next_idx = id_map.len();
            let norm = id_map
                .entry(s)
                .or_insert_with(|| format!("v{next_idx}"))
                .clone();
            out.push(norm);
        }
    };

    for ch in source.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            cur.push(ch);
        } else {
            flush(&mut cur, &mut out, &mut id_map);
            if !ch.is_whitespace() {
                out.push(ch.to_string());
            }
        }
    }
    flush(&mut cur, &mut out, &mut id_map);
    out
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CommonSolutionMatch {
    pub reference_id: String,
    pub surface_jaccard: f64,
    pub alpha_structural_jaccard: f64,
    pub flagged_memorized: bool,
}

/// Compares a candidate code submission against a bank of known common/public solutions
/// using both surface shingles and alpha-normalized structural shingles.
pub fn check_common_solution_similarity(
    candidate_code: &str,
    known_solutions: &[(&str, &str)],
    threshold: f64,
) -> Vec<CommonSolutionMatch> {
    let (cand_surf, _) = compute_shingles_and_minhash(candidate_code);
    let cand_alpha_str = alpha_normalize_code(candidate_code).join(" ");
    let (cand_alpha, _) = compute_shingles_and_minhash(&cand_alpha_str);

    let mut matches = Vec::with_capacity(known_solutions.len());
    for &(ref_id, ref_code) in known_solutions {
        let (ref_surf, _) = compute_shingles_and_minhash(ref_code);
        let ref_alpha_str = alpha_normalize_code(ref_code).join(" ");
        let (ref_alpha, _) = compute_shingles_and_minhash(&ref_alpha_str);

        let surf_j = jaccard_similarity(&cand_surf, &ref_surf);
        let alpha_j = jaccard_similarity(&cand_alpha, &ref_alpha);
        matches.push(CommonSolutionMatch {
            reference_id: ref_id.to_string(),
            surface_jaccard: surf_j,
            alpha_structural_jaccard: alpha_j,
            flagged_memorized: surf_j >= threshold || alpha_j >= threshold,
        });
    }
    matches.sort_by(|a, b| {
        b.alpha_structural_jaccard
            .total_cmp(&a.alpha_structural_jaccard)
    });
    matches
}
