use std::collections::{BTreeMap, BTreeSet};

use bo_domain::{BoResult, LeakageFinding, LeakageReport, TaskBundle, TaskSplit, sha256_str};
use chrono::DateTime;
use serde::{Deserialize, Serialize};

/// External or historical corpus entry checked for contamination and timestamp cutoff.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContaminationCorpusEntry {
    pub entry_id: String,
    pub source: String,
    pub published_utc: String,
    pub text: String,
}

/// Normalized token set and 5-shingle representation for similarity analysis.
#[derive(Debug, Clone)]
pub struct ShingleFingerprint {
    pub task_id: String,
    pub split: TaskSplit,
    pub paired_group_id: Option<String>,
    pub prompt_hash: String,
    pub hidden_hash: String,
    pub shingles: BTreeSet<u64>,
    pub minhash: [u64; 32],
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e3779b97f4a7c15);
    let mut z = x;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
    z ^ (z >> 31)
}

/// Extracts normalized alphanumeric tokens for similarity comparison.
pub fn normalize_tokens(text: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut cur = String::new();
    for ch in text.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            cur.push(ch.to_ascii_lowercase());
        } else if !cur.is_empty() {
            tokens.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        tokens.push(cur);
    }
    tokens
}

/// Builds 5-token shingles (falling back to shorter windows on tiny inputs)
/// and a 32-band MinHash sketch.
pub fn compute_shingles_and_minhash(text: &str) -> (BTreeSet<u64>, [u64; 32]) {
    let tokens = normalize_tokens(text);
    let mut shingles = BTreeSet::new();
    let k = 5usize.min(tokens.len().max(1));
    if tokens.is_empty() {
        shingles.insert(fnv1a_64(b"<empty>"));
    } else if tokens.len() < k {
        shingles.insert(fnv1a_64(tokens.join(" ").as_bytes()));
    } else {
        for win in tokens.windows(k) {
            shingles.insert(fnv1a_64(win.join(" ").as_bytes()));
        }
    }

    let mut minhash = [u64::MAX; 32];
    for &sh in &shingles {
        for (band, slot) in minhash.iter_mut().enumerate() {
            let mixed = splitmix64(sh ^ ((band as u64 + 1).wrapping_mul(0x9e3779b97f4a7c15)));
            if mixed < *slot {
                *slot = mixed;
            }
        }
    }
    (shingles, minhash)
}

pub fn jaccard_similarity(a: &BTreeSet<u64>, b: &BTreeSet<u64>) -> f64 {
    if a.is_empty() && b.is_empty() {
        return 1.0;
    }
    let inter = a.intersection(b).count() as f64;
    let union = a.union(b).count() as f64;
    if union == 0.0 { 0.0 } else { inter / union }
}

pub fn minhash_estimate(a: &[u64; 32], b: &[u64; 32]) -> f64 {
    let matches = a.iter().zip(b.iter()).filter(|(x, y)| x == y).count();
    matches as f64 / 32.0
}

fn task_surface_text(task: &TaskBundle) -> String {
    let mut parts = vec![
        task.displayed_input.title.clone(),
        task.displayed_input.prompt.clone(),
    ];
    for f in &task.displayed_input.starter_files {
        parts.push(f.content.clone());
    }
    for d in &task.displayed_input.source_documents {
        parts.push(d.title.clone());
        parts.push(d.body.clone());
    }
    parts.join("\n")
}

/// Scans a suite of tasks plus optional external contamination corpus entries for:
/// 1. Exact prompt or hidden-spec duplicates.
/// 2. Near-duplicate prompts across independent tasks or between `dev` and `held_out`.
/// 3. External corpus overlap and dataset timestamp cutoff violations.
pub fn audit_suite_leakage(
    suite_id: &str,
    tasks: &[TaskBundle],
    corpus: &[ContaminationCorpusEntry],
    contamination_cutoff_utc: &str,
) -> BoResult<LeakageReport> {
    let cutoff_dt = DateTime::parse_from_rfc3339(contamination_cutoff_utc).ok();
    let mut fps = Vec::with_capacity(tasks.len());
    for task in tasks {
        let surface = task_surface_text(task);
        let (shingles, minhash) = compute_shingles_and_minhash(&surface);
        fps.push(ShingleFingerprint {
            task_id: task.task_id.clone(),
            split: task.split,
            paired_group_id: task.provenance.paired_group_id.clone(),
            prompt_hash: sha256_str(&surface),
            hidden_hash: task.hashes.hidden_hash.clone(),
            shingles,
            minhash,
        });
    }

    let mut findings = Vec::new();
    let mut exact_duplicates = 0usize;
    let mut near_duplicates = 0usize;
    let mut held_out_leaks = 0usize;
    let mut cutoff_violations = 0usize;

    let mut seen_prompt_hash: BTreeMap<&str, &str> = BTreeMap::new();
    let mut seen_hidden_hash: BTreeMap<&str, &str> = BTreeMap::new();

    for fp in &fps {
        if let Some(&prev_id) = seen_prompt_hash.get(fp.prompt_hash.as_str()) {
            exact_duplicates += 1;
            findings.push(LeakageFinding {
                finding_id: format!("leak-exact-{}", findings.len() + 1),
                severity: "critical".to_string(),
                rule: "exact_prompt_duplicate".to_string(),
                task_id: fp.task_id.clone(),
                other_id: prev_id.to_string(),
                jaccard_similarity: 1.0,
                detail: "identical normalized surface input".to_string(),
            });
        } else {
            seen_prompt_hash.insert(&fp.prompt_hash, &fp.task_id);
        }
        if let Some(&prev_id) = seen_hidden_hash.get(fp.hidden_hash.as_str()) {
            exact_duplicates += 1;
            findings.push(LeakageFinding {
                finding_id: format!("leak-hidden-{}", findings.len() + 1),
                severity: "critical".to_string(),
                rule: "exact_hidden_duplicate".to_string(),
                task_id: fp.task_id.clone(),
                other_id: prev_id.to_string(),
                jaccard_similarity: 1.0,
                detail: "identical hidden test specification".to_string(),
            });
        } else {
            seen_hidden_hash.insert(&fp.hidden_hash, &fp.task_id);
        }
    }

    // Pairwise shingle checks: always flag dev-vs-held_out leakage; flag same-split near-duplicates
    // when Jaccard >= 0.85 across distinct tasks.
    for i in 0..fps.len() {
        for j in (i + 1)..fps.len() {
            let a = &fps[i];
            let b = &fps[j];
            // Quick MinHash prefilter before exact Jaccard.
            if minhash_estimate(&a.minhash, &b.minhash) < 0.40 {
                continue;
            }
            let jac = jaccard_similarity(&a.shingles, &b.shingles);
            let cross_split = a.split != b.split;
            if cross_split && jac >= 0.72 {
                held_out_leaks += 1;
                findings.push(LeakageFinding {
                    finding_id: format!("leak-split-{}", findings.len() + 1),
                    severity: "critical".to_string(),
                    rule: "dev_held_out_leakage".to_string(),
                    task_id: a.task_id.clone(),
                    other_id: b.task_id.clone(),
                    jaccard_similarity: jac,
                    detail: format!(
                        "cross-split overlap between {:?} and {:?}",
                        a.split, b.split
                    ),
                });
            } else if !cross_split && jac >= 0.85 {
                near_duplicates += 1;
                findings.push(LeakageFinding {
                    finding_id: format!("leak-near-{}", findings.len() + 1),
                    severity: "warning".to_string(),
                    rule: "near_duplicate_task".to_string(),
                    task_id: a.task_id.clone(),
                    other_id: b.task_id.clone(),
                    jaccard_similarity: jac,
                    detail: "high shingle overlap within same split".to_string(),
                });
            }
        }
    }

    // External contamination corpus + timestamp cutoff checks.
    for entry in corpus {
        let (c_shingles, _) = compute_shingles_and_minhash(&entry.text);
        let entry_dt = DateTime::parse_from_rfc3339(&entry.published_utc).ok();
        let after_cutoff = matches!((cutoff_dt, entry_dt), (Some(c), Some(e)) if e > c);
        if after_cutoff {
            cutoff_violations += 1;
            findings.push(LeakageFinding {
                finding_id: format!("leak-cutoff-{}", findings.len() + 1),
                severity: "critical".to_string(),
                rule: "dataset_timestamp_cutoff_violation".to_string(),
                task_id: entry.entry_id.clone(),
                other_id: contamination_cutoff_utc.to_string(),
                jaccard_similarity: 0.0,
                detail: format!(
                    "corpus entry published {} exceeds cutoff {}",
                    entry.published_utc, contamination_cutoff_utc
                ),
            });
        }
        for fp in &fps {
            let jac = jaccard_similarity(&c_shingles, &fp.shingles);
            if jac >= 0.65 {
                if fp.split == TaskSplit::HeldOut {
                    held_out_leaks += 1;
                } else {
                    near_duplicates += 1;
                }
                findings.push(LeakageFinding {
                    finding_id: format!("leak-corpus-{}", findings.len() + 1),
                    severity: "critical".to_string(),
                    rule: "external_corpus_contamination".to_string(),
                    task_id: fp.task_id.clone(),
                    other_id: entry.entry_id.clone(),
                    jaccard_similarity: jac,
                    detail: format!("overlap with external source '{}'", entry.source),
                });
            }
        }
    }

    let passed = exact_duplicates == 0 && held_out_leaks == 0 && cutoff_violations == 0;
    Ok(LeakageReport {
        suite_id: suite_id.to_string(),
        checked_utc: chrono::Utc::now().to_rfc3339(),
        tasks_scanned: tasks.len(),
        corpus_entries_scanned: corpus.len(),
        contamination_cutoff_utc: contamination_cutoff_utc.to_string(),
        passed,
        exact_duplicates,
        near_duplicates,
        held_out_leaks,
        cutoff_violations,
        findings,
    })
}

/// Computes normalized token Jaccard similarity between two candidate solutions
/// to flag common-solution copying or suspicious identical failure traces.
pub fn solution_similarity(code_a: &str, code_b: &str) -> f64 {
    let (sa, _) = compute_shingles_and_minhash(code_a);
    let (sb, _) = compute_shingles_and_minhash(code_b);
    jaccard_similarity(&sa, &sb)
}
