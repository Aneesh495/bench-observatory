use bo_domain::PairedComparison;
use serde::{Deserialize, Serialize};

/// Multiple-comparison adjusted paired hypothesis test using Benjamini-Hochberg FDR
/// alongside statistical power and minimum detectable effect size estimates.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AdjustedPairedTest {
    pub subject_a: String,
    pub subject_b: String,
    pub paired_n: usize,
    pub raw_p_value: f64,
    pub bh_adjusted_p_value: f64,
    pub significant_at_05: bool,
    pub mde_80_power: f64,
    pub achieved_power_est: f64,
}

/// Applies Benjamini-Hochberg false discovery rate (FDR) correction across all
/// paired comparisons and estimates statistical power at alpha=0.05.
pub fn analyze_paired_power_and_fdr(comparisons: &[PairedComparison]) -> Vec<AdjustedPairedTest> {
    let m = comparisons.len();
    if m == 0 {
        return Vec::new();
    }

    let mut indexed: Vec<(usize, f64)> = comparisons
        .iter()
        .enumerate()
        .map(|(i, c)| (i, c.mcnemar_p_value))
        .collect();
    indexed.sort_by(|a, b| a.1.total_cmp(&b.1));

    let mut adj = vec![1.0_f64; m];
    let mut running_min = 1.0_f64;
    for rank_rev in (0..m).rev() {
        let (orig_idx, raw_p) = indexed[rank_rev];
        let rank = (rank_rev + 1) as f64;
        let candidate = (raw_p * m as f64 / rank).min(1.0);
        running_min = running_min.min(candidate);
        adj[orig_idx] = running_min;
    }

    comparisons
        .iter()
        .enumerate()
        .map(|(idx, c)| {
            let n = c.paired_task_count.max(1) as f64;
            let discordant = (c.a_only_wins + c.b_only_wins) as f64;
            let disc_rate = (discordant / n).max(0.01);
            // Normal approximation MDE for paired McNemar at 80% power, alpha=0.05 (z_a=1.96, z_b=0.84)
            let mde = ((1.96 + 0.8416) * (disc_rate / n).sqrt()).clamp(0.0, 1.0);
            let se = (disc_rate / n).sqrt().max(1e-6);
            let z_obs = c.rate_delta_a_minus_b.abs() / se;
            let achieved = normal_cdf(z_obs - 1.959964);

            AdjustedPairedTest {
                subject_a: c.subject_a.clone(),
                subject_b: c.subject_b.clone(),
                paired_n: c.paired_task_count,
                raw_p_value: c.mcnemar_p_value,
                bh_adjusted_p_value: adj[idx],
                significant_at_05: adj[idx] < 0.05,
                mde_80_power: mde,
                achieved_power_est: achieved,
            }
        })
        .collect()
}

fn normal_cdf(x: f64) -> f64 {
    let z = x / std::f64::consts::SQRT_2;
    let abs_z = z.abs();
    let t = 1.0 / (1.0 + 0.3275911 * abs_z);
    let poly = t
        * (0.254829592
            + t * (-0.284496736 + t * (1.421413741 + t * (-1.453152027 + t * 1.061405429))));
    let erfc_abs = poly * (-abs_z * abs_z).exp();
    let erf_val = if z >= 0.0 {
        1.0 - erfc_abs
    } else {
        erfc_abs - 1.0
    };
    (0.5 * (1.0 + erf_val)).clamp(0.0, 1.0)
}
