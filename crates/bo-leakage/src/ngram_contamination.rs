use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::detector::normalize_tokens;

/// Span of exact matching normalized tokens linking a candidate or task back to a source entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OverlapSpan {
    pub start_token_index: usize,
    pub matched_ngram: String,
}

/// Asymmetric containment and attribution report between a query document and a reference corpus item.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ContainmentAttributionReport {
    pub query_id: String,
    pub reference_id: String,
    pub ngram_width: usize,
    pub query_ngram_count: usize,
    pub reference_ngram_count: usize,
    pub shared_ngram_count: usize,
    pub containment_query_in_ref: f64,
    pub containment_ref_in_query: f64,
    pub evidence_spans: Vec<OverlapSpan>,
}

fn token_ngrams(tokens: &[String], width: usize) -> Vec<(usize, String)> {
    if width == 0 || tokens.len() < width {
        return Vec::new();
    }
    tokens
        .windows(width)
        .enumerate()
        .map(|(i, w)| (i, w.join(" ")))
        .collect()
}

/// Computes directed n-gram containment coefficients and collects concrete overlapping
/// phrase evidence spans (capped at `max_spans`) for auditability.
pub fn compute_ngram_containment(
    query_id: &str,
    query_text: &str,
    reference_id: &str,
    reference_text: &str,
    ngram_width: usize,
    max_spans: usize,
) -> ContainmentAttributionReport {
    let q_toks = normalize_tokens(query_text);
    let r_toks = normalize_tokens(reference_text);

    let q_grams = token_ngrams(&q_toks, ngram_width);
    let r_grams = token_ngrams(&r_toks, ngram_width);

    let r_set: BTreeSet<String> = r_grams.iter().map(|(_, g)| g.clone()).collect();
    let q_set: BTreeSet<String> = q_grams.iter().map(|(_, g)| g.clone()).collect();

    let shared: BTreeSet<String> = q_set.intersection(&r_set).cloned().collect();
    let mut evidence = Vec::new();
    let mut seen_spans = BTreeSet::new();
    for (idx, g) in &q_grams {
        if shared.contains(g) && seen_spans.insert(g.clone()) {
            evidence.push(OverlapSpan {
                start_token_index: *idx,
                matched_ngram: g.clone(),
            });
            if evidence.len() >= max_spans {
                break;
            }
        }
    }

    let c_q_in_r = if q_set.is_empty() {
        0.0
    } else {
        shared.len() as f64 / q_set.len() as f64
    };
    let c_r_in_q = if r_set.is_empty() {
        0.0
    } else {
        shared.len() as f64 / r_set.len() as f64
    };

    ContainmentAttributionReport {
        query_id: query_id.to_string(),
        reference_id: reference_id.to_string(),
        ngram_width,
        query_ngram_count: q_set.len(),
        reference_ngram_count: r_set.len(),
        shared_ngram_count: shared.len(),
        containment_query_in_ref: c_q_in_r,
        containment_ref_in_query: c_r_in_q,
        evidence_spans: evidence,
    }
}

/// Scans one prompt/corpus pair matrix and returns all pairs exceeding `min_containment`.
pub fn scan_containment_matrix(
    queries: &[(String, String)],
    references: &[(String, String)],
    ngram_width: usize,
    min_containment: f64,
) -> Vec<ContainmentAttributionReport> {
    let mut ref_index: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    let mut ref_sets: Vec<BTreeSet<String>> = Vec::with_capacity(references.len());

    for (r_idx, (_id, body)) in references.iter().enumerate() {
        let toks = normalize_tokens(body);
        let grams: BTreeSet<String> = token_ngrams(&toks, ngram_width)
            .into_iter()
            .map(|(_, g)| g)
            .collect();
        for g in &grams {
            ref_index.entry(g.clone()).or_default().push(r_idx);
        }
        ref_sets.push(grams);
    }

    let mut flagged = Vec::new();
    for (q_id, q_body) in queries {
        let q_toks = normalize_tokens(q_body);
        let q_grams = token_ngrams(&q_toks, ngram_width);
        let q_set: BTreeSet<String> = q_grams.iter().map(|(_, g)| g.clone()).collect();
        if q_set.is_empty() {
            continue;
        }
        let mut candidates: BTreeMap<usize, usize> = BTreeMap::new();
        for g in &q_set {
            if let Some(ids) = ref_index.get(g) {
                for &r_idx in ids {
                    *candidates.entry(r_idx).or_insert(0) += 1;
                }
            }
        }
        for (r_idx, hit_count) in candidates {
            let c_q = hit_count as f64 / q_set.len() as f64;
            let c_r = if ref_sets[r_idx].is_empty() {
                0.0
            } else {
                hit_count as f64 / ref_sets[r_idx].len() as f64
            };
            if c_q >= min_containment || c_r >= min_containment {
                let (ref_id, ref_body) = &references[r_idx];
                flagged.push(compute_ngram_containment(
                    q_id,
                    q_body,
                    ref_id,
                    ref_body,
                    ngram_width,
                    8,
                ));
            }
        }
    }
    flagged
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_exact_ngram_containment_and_emits_evidence_spans() {
        let rep = compute_ngram_containment(
            "t1",
            "implement a thread safe token bucket rate limiter in python",
            "ref-pub-1",
            "exercise: implement a thread safe token bucket rate limiter with tests",
            4,
            5,
        );
        assert!(rep.shared_ngram_count >= 3);
        assert!(rep.containment_query_in_ref > 0.4);
        assert!(!rep.evidence_spans.is_empty());
    }

    #[test]
    fn inverted_matrix_filters_below_threshold() {
        let q = vec![(
            "q1".to_string(),
            "alpha beta gamma delta epsilon".to_string(),
        )];
        let r = vec![
            (
                "r1".to_string(),
                "unrelated text about compilers and memory".to_string(),
            ),
            (
                "r2".to_string(),
                "preamble alpha beta gamma delta epsilon coda".to_string(),
            ),
        ];
        let hits = scan_containment_matrix(&q, &r, 3, 0.5);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].reference_id, "r2");
    }
}
