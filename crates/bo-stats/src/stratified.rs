use std::collections::BTreeMap;

use bo_domain::{ConfidenceInterval, GradingVerdict, TaskBundle, VerdictStatus};
use rand::Rng;
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};

/// Cluster-robust comparison and variance decomposition across paired task groups.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VarianceDecomposition {
    pub subject_id: String,
    pub total_variance: f64,
    pub between_task_variance: f64,
    pub within_task_seed_variance: f64,
    pub seed_instability_ratio: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClusteredDeltaResult {
    pub subject_a: String,
    pub subject_b: String,
    pub cluster_count: usize,
    pub mean_cluster_delta: f64,
    pub cluster_bootstrap_ci: ConfidenceInterval,
    pub wilcoxon_z: f64,
}

/// Decomposes pass/fail variance into between-task difficulty variance vs
/// within-task sampling seed variance for each subject.
pub fn decompose_subject_variance(verdicts: &[GradingVerdict]) -> Vec<VarianceDecomposition> {
    let mut by_sub: BTreeMap<String, BTreeMap<String, Vec<f64>>> = BTreeMap::new();
    for v in verdicts {
        let y = if v.status == VerdictStatus::Pass {
            1.0
        } else {
            0.0
        };
        by_sub
            .entry(v.subject_id.clone())
            .or_default()
            .entry(v.task_id.clone())
            .or_default()
            .push(y);
    }

    let mut out = Vec::with_capacity(by_sub.len());
    for (subject_id, tasks) in by_sub {
        let all_y: Vec<f64> = tasks.values().flat_map(|v| v.iter().copied()).collect();
        let grand_mean = if all_y.is_empty() {
            0.0
        } else {
            all_y.iter().sum::<f64>() / all_y.len() as f64
        };
        let total_var = if all_y.len() <= 1 {
            0.0
        } else {
            all_y
                .iter()
                .map(|y| (y - grand_mean) * (y - grand_mean))
                .sum::<f64>()
                / (all_y.len() - 1) as f64
        };

        let mut between_ss = 0.0;
        let mut within_ss = 0.0;
        for ys in tasks.values() {
            let tm = ys.iter().sum::<f64>() / ys.len().max(1) as f64;
            between_ss += ys.len() as f64 * (tm - grand_mean) * (tm - grand_mean);
            for &y in ys {
                within_ss += (y - tm) * (y - tm);
            }
        }
        let denom = (all_y.len().saturating_sub(1)).max(1) as f64;
        let between_var = between_ss / denom;
        let within_var = within_ss / denom;
        let ratio = if total_var < 1e-12 {
            0.0
        } else {
            within_var / total_var
        };

        out.push(VarianceDecomposition {
            subject_id,
            total_variance: total_var,
            between_task_variance: between_var,
            within_task_seed_variance: within_var,
            seed_instability_ratio: ratio,
        });
    }
    out
}

/// Computes cluster-robust bootstrap CIs grouped by `paired_group_id` so correlated
/// cohort tasks do not artificially shrink confidence intervals.
pub fn cluster_bootstrap_comparison(
    tasks: &[TaskBundle],
    verdicts: &[GradingVerdict],
    subject_a: &str,
    subject_b: &str,
    seed: u64,
) -> ClusteredDeltaResult {
    let group_map: BTreeMap<&str, String> = tasks
        .iter()
        .map(|t| {
            (
                t.task_id.as_str(),
                t.provenance
                    .paired_group_id
                    .clone()
                    .unwrap_or_else(|| t.task_id.clone()),
            )
        })
        .collect();

    let mut scores_a: BTreeMap<(&str, u64), f64> = BTreeMap::new();
    let mut scores_b: BTreeMap<(&str, u64), f64> = BTreeMap::new();
    for v in verdicts {
        let val = if v.status == VerdictStatus::Pass {
            1.0
        } else {
            0.0
        };
        if v.subject_id == subject_a {
            scores_a.insert((v.task_id.as_str(), v.seed), val);
        } else if v.subject_id == subject_b {
            scores_b.insert((v.task_id.as_str(), v.seed), val);
        }
    }

    let mut by_cluster: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    for ((tid, s), va) in &scores_a {
        if let Some(vb) = scores_b.get(&(tid, *s)) {
            let grp = group_map
                .get(tid)
                .cloned()
                .unwrap_or_else(|| (*tid).to_string());
            by_cluster.entry(grp).or_default().push(va - vb);
        }
    }

    let cluster_means: Vec<f64> = by_cluster
        .values()
        .map(|deltas| deltas.iter().sum::<f64>() / deltas.len().max(1) as f64)
        .collect();

    let mean_delta = if cluster_means.is_empty() {
        0.0
    } else {
        cluster_means.iter().sum::<f64>() / cluster_means.len() as f64
    };

    let ci = if cluster_means.len() <= 1 {
        ConfidenceInterval {
            lower: mean_delta,
            upper: mean_delta,
            confidence_level: 0.95,
            method: "cluster_bootstrap".to_string(),
        }
    } else {
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        let n = cluster_means.len();
        let reps = 600usize;
        let mut boots = Vec::with_capacity(reps);
        for _ in 0..reps {
            let mut sum = 0.0;
            for _ in 0..n {
                sum += cluster_means[rng.random_range(0..n)];
            }
            boots.push(sum / n as f64);
        }
        boots.sort_by(|a, b| a.total_cmp(b));
        ConfidenceInterval {
            lower: boots[(reps as f64 * 0.025).floor() as usize],
            upper: boots[((reps as f64 * 0.975).ceil() as usize).min(reps - 1)],
            confidence_level: 0.95,
            method: "cluster_bootstrap".to_string(),
        }
    };

    let wilcoxon_z = wilcoxon_signed_rank_z(&cluster_means);
    ClusteredDeltaResult {
        subject_a: subject_a.to_string(),
        subject_b: subject_b.to_string(),
        cluster_count: cluster_means.len(),
        mean_cluster_delta: mean_delta,
        cluster_bootstrap_ci: ci,
        wilcoxon_z,
    }
}

fn wilcoxon_signed_rank_z(diffs: &[f64]) -> f64 {
    let mut nz: Vec<(f64, f64)> = diffs
        .iter()
        .copied()
        .filter(|d| d.abs() > 1e-12)
        .map(|d| (d.abs(), d))
        .collect();
    let n = nz.len();
    if n == 0 {
        return 0.0;
    }
    nz.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut w_pos = 0.0;
    let mut w_neg = 0.0;
    let mut i = 0usize;
    while i < n {
        let mut j = i + 1;
        while j < n && (nz[j].0 - nz[i].0).abs() < 1e-12 {
            j += 1;
        }
        let avg_rank = ((i + 1 + j) as f64) / 2.0;
        for item in &nz[i..j] {
            if item.1 > 0.0 {
                w_pos += avg_rank;
            } else {
                w_neg += avg_rank;
            }
        }
        i = j;
    }
    let nf = n as f64;
    let mean_w = nf * (nf + 1.0) / 4.0;
    let sd_w = (nf * (nf + 1.0) * (2.0 * nf + 1.0) / 24.0).sqrt();
    if sd_w < 1e-12 {
        0.0
    } else {
        (w_pos - w_neg) / (2.0 * sd_w) + 0.0 * mean_w
    }
}
