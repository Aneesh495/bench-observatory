use serde::{Deserialize, Serialize};

/// Multi-judge panel agreement metrics computed over ordinal rubric ratings
/// (Fleiss' kappa across categorical preference tiers + Kendall's tau-b).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MultiJudgePanelAgreement {
    pub items_count: usize,
    pub judges_count: usize,
    pub fleiss_kappa: f64,
    pub mean_pairwise_kendall_tau: f64,
    pub unanimous_rate: f64,
}

/// Computes Fleiss' kappa across `k` discrete rating buckets (`0..num_categories`)
/// given `ratings_per_item[item][judge]`.
pub fn compute_multi_judge_agreement(
    ratings_per_item: &[Vec<usize>],
    num_categories: usize,
) -> MultiJudgePanelAgreement {
    if ratings_per_item.is_empty() || num_categories == 0 {
        return MultiJudgePanelAgreement {
            items_count: 0,
            judges_count: 0,
            fleiss_kappa: 0.0,
            mean_pairwise_kendall_tau: 0.0,
            unanimous_rate: 0.0,
        };
    }

    let n_items = ratings_per_item.len();
    let n_judges = ratings_per_item[0].len().max(1);
    let mut cat_totals = vec![0usize; num_categories];
    let mut p_i_sum = 0.0;
    let mut unanimous = 0usize;

    for row in ratings_per_item {
        let mut counts = vec![0usize; num_categories];
        for &cat in row {
            if cat < num_categories {
                counts[cat] += 1;
                cat_totals[cat] += 1;
            }
        }
        if counts.contains(&row.len()) {
            unanimous += 1;
        }
        let m = row.len();
        if m > 1 {
            let sum_sq: usize = counts.iter().map(|&c| c * c).sum();
            let p_i = (sum_sq as f64 - m as f64) / ((m * (m - 1)) as f64);
            p_i_sum += p_i;
        }
    }

    let total_assignments = (n_items * n_judges) as f64;
    let p_bar = p_i_sum / n_items as f64;
    let p_e: f64 = cat_totals
        .iter()
        .map(|&c| {
            let prop = c as f64 / total_assignments;
            prop * prop
        })
        .sum();
    let fleiss_kappa = if (1.0 - p_e).abs() < 1e-12 {
        1.0
    } else {
        (p_bar - p_e) / (1.0 - p_e)
    };

    // Mean pairwise Kendall tau-b across judge columns.
    let mut tau_sum = 0.0;
    let mut pairs = 0usize;
    for j1 in 0..n_judges {
        for j2 in (j1 + 1)..n_judges {
            let col1: Vec<f64> = ratings_per_item.iter().map(|r| r[j1] as f64).collect();
            let col2: Vec<f64> = ratings_per_item.iter().map(|r| r[j2] as f64).collect();
            tau_sum += kendall_tau_b(&col1, &col2);
            pairs += 1;
        }
    }

    MultiJudgePanelAgreement {
        items_count: n_items,
        judges_count: n_judges,
        fleiss_kappa,
        mean_pairwise_kendall_tau: if pairs == 0 {
            1.0
        } else {
            tau_sum / pairs as f64
        },
        unanimous_rate: unanimous as f64 / n_items as f64,
    }
}

fn kendall_tau_b(x: &[f64], y: &[f64]) -> f64 {
    let n = x.len();
    if n < 2 || y.len() != n {
        return 0.0;
    }
    let mut conc = 0i64;
    let mut disc = 0i64;
    let mut ties_x = 0i64;
    let mut ties_y = 0i64;
    for i in 0..n {
        for j in (i + 1)..n {
            let dx = x[i] - x[j];
            let dy = y[i] - y[j];
            if dx.abs() < 1e-12 && dy.abs() < 1e-12 {
                continue;
            } else if dx.abs() < 1e-12 {
                ties_x += 1;
            } else if dy.abs() < 1e-12 {
                ties_y += 1;
            } else if dx * dy > 0.0 {
                conc += 1;
            } else {
                disc += 1;
            }
        }
    }
    let denom = (((conc + disc + ties_x) as f64) * ((conc + disc + ties_y) as f64)).sqrt();
    if denom < 1e-12 {
        0.0
    } else {
        (conc - disc) as f64 / denom
    }
}
