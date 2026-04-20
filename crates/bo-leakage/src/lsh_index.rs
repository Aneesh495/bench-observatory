use std::collections::{BTreeMap, BTreeSet};

use bo_domain::{BoResult, TaskBundle};
use serde::{Deserialize, Serialize};

use crate::detector::{compute_shingles_and_minhash, jaccard_similarity};

/// Locality-Sensitive Hashing (LSH) bucket index over 32-band MinHash signatures
/// enabling sub-quadratic duplicate and contamination screening on large task catalogs.
#[derive(Debug, Clone)]
pub struct LshLeakageIndex {
    bands: usize,
    rows_per_band: usize,
    buckets: Vec<BTreeMap<u64, Vec<usize>>>,
    task_ids: Vec<String>,
    shingles: Vec<BTreeSet<u64>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LshCandidatePair {
    pub task_a: String,
    pub task_b: String,
    pub jaccard_similarity: f64,
}

impl LshLeakageIndex {
    pub fn build(tasks: &[TaskBundle]) -> BoResult<Self> {
        let bands = 8usize;
        let rows_per_band = 4usize;
        let mut buckets = vec![BTreeMap::<u64, Vec<usize>>::new(); bands];
        let mut task_ids = Vec::with_capacity(tasks.len());
        let mut shingles = Vec::with_capacity(tasks.len());

        for (idx, t) in tasks.iter().enumerate() {
            let text = format!(
                "{}\n{}\n{}",
                t.displayed_input.title,
                t.displayed_input.prompt,
                t.displayed_input
                    .starter_files
                    .iter()
                    .map(|f| f.content.as_str())
                    .collect::<Vec<_>>()
                    .join("\n")
            );
            let (sh, mh) = compute_shingles_and_minhash(&text);
            for (b, slot) in buckets.iter_mut().enumerate() {
                let start = b * rows_per_band;
                let mut band_hash = 0xcbf29ce484222325_u64;
                for &val in &mh[start..start + rows_per_band] {
                    band_hash ^= val;
                    band_hash = band_hash.wrapping_mul(0x100000001b3);
                }
                slot.entry(band_hash).or_default().push(idx);
            }
            task_ids.push(t.task_id.clone());
            shingles.push(sh);
        }

        Ok(Self {
            bands,
            rows_per_band,
            buckets,
            task_ids,
            shingles,
        })
    }

    pub fn band_config(&self) -> (usize, usize) {
        (self.bands, self.rows_per_band)
    }

    /// Queries all candidate pairs colliding in at least one LSH band whose exact
    /// 5-shingle Jaccard similarity exceeds `min_jaccard`.
    pub fn find_similar_pairs(&self, min_jaccard: f64) -> Vec<LshCandidatePair> {
        let mut seen_pairs: BTreeSet<(usize, usize)> = BTreeSet::new();
        let mut out = Vec::new();
        for band in &self.buckets {
            for indices in band.values() {
                if indices.len() < 2 {
                    continue;
                }
                for i in 0..indices.len() {
                    for j in (i + 1)..indices.len() {
                        let a = indices[i].min(indices[j]);
                        let b = indices[i].max(indices[j]);
                        if seen_pairs.insert((a, b)) {
                            let jac = jaccard_similarity(&self.shingles[a], &self.shingles[b]);
                            if jac >= min_jaccard {
                                out.push(LshCandidatePair {
                                    task_a: self.task_ids[a].clone(),
                                    task_b: self.task_ids[b].clone(),
                                    jaccard_similarity: jac,
                                });
                            }
                        }
                    }
                }
            }
        }
        out.sort_by(|x, y| y.jaccard_similarity.total_cmp(&x.jaccard_similarity));
        out
    }
}
