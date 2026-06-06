use serde::{Deserialize, Serialize};

/// Sequential Probability Ratio Test (SPRT) decision for comparing a candidate
/// subject against a reference threshold without fixed-horizon peeking bias.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SequentialDecision {
    pub observations: usize,
    pub successes: usize,
    pub empirical_rate: f64,
    pub log_likelihood_ratio: f64,
    pub upper_bound: f64,
    pub lower_bound: f64,
    pub decision: String,
    pub anytime_lower_95: f64,
    pub anytime_upper_95: f64,
}

/// Evaluates Wald's SPRT (`H0: p <= p0` vs `H1: p >= p1`) with `alpha=0.05`, `beta=0.10`,
/// plus a time-uniform Hoeffding confidence sequence.
pub fn evaluate_sequential_sprt(
    outcomes: &[bool],
    p0: f64,
    p1: f64,
    alpha: f64,
    beta: f64,
) -> SequentialDecision {
    let n = outcomes.len();
    let k = outcomes.iter().filter(|&&b| b).count();
    let p0c = p0.clamp(1e-4, 1.0 - 1e-4);
    let p1c = p1.clamp(1e-4, 1.0 - 1e-4);
    let upper = ((1.0 - beta) / alpha.max(1e-6)).ln();
    let lower = (beta.max(1e-6) / (1.0 - alpha)).ln();

    let llr = if n == 0 {
        0.0
    } else {
        let kf = k as f64;
        let nf = n as f64;
        kf * (p1c / p0c).ln() + (nf - kf) * ((1.0 - p1c) / (1.0 - p0c)).ln()
    };

    let decision = if llr >= upper {
        "accept_h1_superior".to_string()
    } else if llr <= lower {
        "accept_h0_non_superior".to_string()
    } else {
        "continue_sampling".to_string()
    };

    let rate = if n == 0 { 0.0 } else { k as f64 / n as f64 };
    // Time-uniform mixture-like Hoeffding radius with 0.05 error budget
    let radius = if n == 0 {
        1.0
    } else {
        let nf = n as f64;
        ((2.0 * (nf + 1.0).ln() + (2.0 / 0.05_f64).ln()) / (2.0 * nf)).sqrt()
    };

    SequentialDecision {
        observations: n,
        successes: k,
        empirical_rate: rate,
        log_likelihood_ratio: llr,
        upper_bound: upper,
        lower_bound: lower,
        decision,
        anytime_lower_95: (rate - radius).clamp(0.0, 1.0),
        anytime_upper_95: (rate + radius).clamp(0.0, 1.0),
    }
}
