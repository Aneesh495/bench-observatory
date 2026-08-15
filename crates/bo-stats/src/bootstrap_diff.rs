use rand::Rng;
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};

/// Non-parametric paired effect-size and Monte Carlo permutation test report.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PairedEffectSizeReport {
    pub paired_n: usize,
    pub rate_a: f64,
    pub rate_b: f64,
    pub rate_diff: f64,
    pub cohens_h: f64,
    pub odds_ratio_haldane: f64,
    pub permutation_p_value: f64,
}

/// Computes Cohen's h arcsine effect size (`2*asin(sqrt(p1)) - 2*asin(sqrt(p2))`),
/// Haldane-corrected paired odds ratio, and a Monte Carlo paired sign-flip permutation p-value.
pub fn compute_paired_effect_size(
    paired_a: &[bool],
    paired_b: &[bool],
    permutations: usize,
    seed: u64,
) -> PairedEffectSizeReport {
    let n = paired_a.len().min(paired_b.len());
    if n == 0 {
        return PairedEffectSizeReport {
            paired_n: 0,
            rate_a: 0.0,
            rate_b: 0.0,
            rate_diff: 0.0,
            cohens_h: 0.0,
            odds_ratio_haldane: 1.0,
            permutation_p_value: 1.0,
        };
    }

    let mut sum_a = 0usize;
    let mut sum_b = 0usize;
    let mut a_only = 0usize;
    let mut b_only = 0usize;
    let mut diffs = Vec::with_capacity(n);

    for i in 0..n {
        let a = paired_a[i];
        let b = paired_b[i];
        if a {
            sum_a += 1;
        }
        if b {
            sum_b += 1;
        }
        if a && !b {
            a_only += 1;
        } else if b && !a {
            b_only += 1;
        }
        let d = (if a { 1i32 } else { 0 }) - (if b { 1i32 } else { 0 });
        if d != 0 {
            diffs.push(d);
        }
    }

    let pa = sum_a as f64 / n as f64;
    let pb = sum_b as f64 / n as f64;
    let h = 2.0 * pa.sqrt().asin() - 2.0 * pb.sqrt().asin();
    let odds = (a_only as f64 + 0.5) / (b_only as f64 + 0.5);

    let obs_abs: i32 = diffs.iter().sum::<i32>().abs();
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    let perm_count = permutations.max(200);
    let mut extreme = 0usize;
    for _ in 0..perm_count {
        let mut s = 0i32;
        for &d in &diffs {
            if rng.random::<bool>() {
                s += d;
            } else {
                s -= d;
            }
        }
        if s.abs() >= obs_abs {
            extreme += 1;
        }
    }
    let p_val = (extreme as f64 + 1.0) / (perm_count as f64 + 1.0);

    PairedEffectSizeReport {
        paired_n: n,
        rate_a: pa,
        rate_b: pb,
        rate_diff: pa - pb,
        cohens_h: h,
        odds_ratio_haldane: odds,
        permutation_p_value: p_val,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strong_discordant_pair_yields_large_cohens_h_and_small_p() {
        let a = vec![true; 30];
        let b = vec![false; 30];
        let rep = compute_paired_effect_size(&a, &b, 1000, 42);
        assert!(rep.cohens_h > 2.5);
        assert!(rep.permutation_p_value < 0.01);
        assert!(rep.odds_ratio_haldane > 10.0);
    }
}
