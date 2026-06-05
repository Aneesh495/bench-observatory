use std::collections::BTreeSet;

use bo_domain::RepoFile;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TokenEditQualityReport {
    pub token_edit_distance: usize,
    pub hunk_locality_score: f64,
    pub untouched_files_preserved: bool,
    pub added_dead_lines: usize,
    pub overall_edit_score: f64,
}

fn tokenize_code(src: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for ch in src.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            cur.push(ch);
        } else {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
            if !ch.is_whitespace() {
                out.push(ch.to_string());
            }
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// Computes bounded Levenshtein distance over tokenized source lines/tokens.
pub fn token_levenshtein(a: &[String], b: &[String]) -> usize {
    if a.is_empty() {
        return b.len();
    }
    if b.is_empty() {
        return a.len();
    }
    let m = a.len().min(600);
    let n = b.len().min(600);
    let mut prev: Vec<usize> = (0..=n).collect();
    let mut cur = vec![0usize; n + 1];
    for i in 1..=m {
        cur[0] = i;
        for j in 1..=n {
            let cost = if a[i - 1] == b[j - 1] { 0 } else { 1 };
            cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[n]
}

/// Evaluates edit minimality, locality, and untouched-file preservation across
/// starter vs candidate repository files.
pub fn compute_token_edit_quality(
    starter_files: &[RepoFile],
    candidate_files: &[RepoFile],
) -> TokenEditQualityReport {
    if starter_files.is_empty() {
        return TokenEditQualityReport {
            token_edit_distance: 0,
            hunk_locality_score: 1.0,
            untouched_files_preserved: true,
            added_dead_lines: 0,
            overall_edit_score: 1.0,
        };
    }

    let starter_paths: BTreeSet<&str> = starter_files.iter().map(|f| f.path.as_str()).collect();
    let mut total_dist = 0usize;
    let mut total_starter_tokens = 1usize;
    let mut untouched_preserved = true;
    let mut added_dead = 0usize;

    for sf in starter_files {
        let s_toks = tokenize_code(&sf.content);
        total_starter_tokens += s_toks.len();
        if let Some(cf) = candidate_files.iter().find(|f| f.path == sf.path) {
            let c_toks = tokenize_code(&cf.content);
            total_dist += token_levenshtein(&s_toks, &c_toks);
            for line in cf.content.lines() {
                let t = line.trim();
                if t == "pass" || t == "TODO" || t.starts_with("# unused") {
                    added_dead += 1;
                }
            }
        } else {
            untouched_preserved = false;
            total_dist += s_toks.len();
        }
    }

    for cf in candidate_files {
        if !starter_paths.contains(cf.path.as_str()) {
            untouched_preserved = false;
            total_dist += tokenize_code(&cf.content).len();
        }
    }

    let ratio = (total_dist as f64 / total_starter_tokens as f64).min(2.0);
    let locality = (1.0 - ratio * 0.35).clamp(0.15, 1.0);
    let dead_penalty = (added_dead as f64 * 0.05).min(0.25);
    let preserve_bonus = if untouched_preserved { 0.0 } else { 0.15 };
    let overall = (locality - dead_penalty - preserve_bonus).clamp(0.1, 1.0);

    TokenEditQualityReport {
        token_edit_distance: total_dist,
        hunk_locality_score: locality,
        untouched_files_preserved: untouched_preserved,
        added_dead_lines: added_dead,
        overall_edit_score: overall,
    }
}
