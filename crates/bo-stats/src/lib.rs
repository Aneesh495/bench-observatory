pub mod stats;

pub use stats::{bootstrap_mean_ci, summarize_campaign, unbiased_pass_at_k, wilson_ci_95};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unbiased_pass_at_k_matches_humaneval_formula() {
        // n=5, c=0 => 0.0
        assert!((unbiased_pass_at_k(5, 0, 1) - 0.0).abs() < 1e-12);
        // n=5, c=5 => 1.0
        assert!((unbiased_pass_at_k(5, 5, 1) - 1.0).abs() < 1e-12);
        // n=4, c=2, k=1 => 0.5
        assert!((unbiased_pass_at_k(4, 2, 1) - 0.5).abs() < 1e-12);
        // n=4, c=2, k=2 => 1 - C(2,2)/C(4,2) = 1 - 1/6 = 5/6
        assert!((unbiased_pass_at_k(4, 2, 2) - (5.0 / 6.0)).abs() < 1e-12);
        // n=4, c=2, k=3 => 1.0 since n-c = 2 < 3
        assert!((unbiased_pass_at_k(4, 2, 3) - 1.0).abs() < 1e-12);
    }

    #[test]
    fn wilson_and_bootstrap_bounds_are_valid() {
        let w = wilson_ci_95(50.0, 100);
        assert!(w.lower > 0.39 && w.lower < 0.50);
        assert!(w.upper > 0.50 && w.upper < 0.61);

        let b = bootstrap_mean_ci(&[0.0, 1.0, 1.0, 0.0, 1.0], 77, 400);
        assert!(b.lower >= 0.0 && b.upper <= 1.0 && b.lower <= b.upper);
    }
}
