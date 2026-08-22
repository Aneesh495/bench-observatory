use std::collections::BTreeMap;

use bo_domain::CampaignSummary;
use bo_stats::analyze_paired_power_and_fdr;
use serde::{Deserialize, Serialize};

/// Pairwise model ranking separation tier after Benjamini-Hochberg FDR adjustment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SeparationTier {
    StatisticallyDistinct,
    PracticalDeltaInsufficientPower,
    StatisticallyTied,
}

/// Complete pairwise rank-separation summary row across a campaign leaderboard.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LeaderboardRankPair {
    pub higher_subject: String,
    pub lower_subject: String,
    pub rank_higher: usize,
    pub rank_lower: usize,
    pub pass_rate_gap: f64,
    pub bh_adjusted_p_value: f64,
    pub mde_80_power: f64,
    pub separation_tier: SeparationTier,
}

/// Sorts campaign subjects by hard pass rate descending and evaluates statistically
/// distinguishable rank separations with FDR adjustment and 80%-power MDE checks.
pub fn compute_leaderboard_separation(summary: &CampaignSummary) -> Vec<LeaderboardRankPair> {
    let mut ranked: Vec<(&str, f64)> = summary
        .subjects
        .iter()
        .map(|s| (s.subject_id.as_str(), s.hard_pass_rate))
        .collect();
    ranked.sort_by(|a, b| {
        b.1.partial_cmp(&a.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.0.cmp(b.0))
    });

    let mut rank_of = BTreeMap::new();
    let mut rate_of = BTreeMap::new();
    for (idx, (id, rate)) in ranked.iter().enumerate() {
        rank_of.insert(*id, idx + 1);
        rate_of.insert(*id, *rate);
    }

    let adjusted = analyze_paired_power_and_fdr(&summary.paired_comparisons);
    let mut out = Vec::with_capacity(adjusted.len());

    for t in adjusted {
        let r_a = rate_of.get(t.subject_a.as_str()).copied().unwrap_or(0.0);
        let r_b = rate_of.get(t.subject_b.as_str()).copied().unwrap_or(0.0);
        let (hi, lo, gap) = if r_a >= r_b {
            (t.subject_a.clone(), t.subject_b.clone(), r_a - r_b)
        } else {
            (t.subject_b.clone(), t.subject_a.clone(), r_b - r_a)
        };
        let rank_hi = rank_of.get(hi.as_str()).copied().unwrap_or(0);
        let rank_lo = rank_of.get(lo.as_str()).copied().unwrap_or(0);

        let tier = if t.significant_at_05 {
            SeparationTier::StatisticallyDistinct
        } else if gap >= 0.02 {
            SeparationTier::PracticalDeltaInsufficientPower
        } else {
            SeparationTier::StatisticallyTied
        };

        out.push(LeaderboardRankPair {
            higher_subject: hi,
            lower_subject: lo,
            rank_higher: rank_hi,
            rank_lower: rank_lo,
            pass_rate_gap: gap,
            bh_adjusted_p_value: t.bh_adjusted_p_value,
            mde_80_power: t.mde_80_power,
            separation_tier: tier,
        });
    }
    out.sort_by(|a, b| {
        a.rank_higher
            .cmp(&b.rank_higher)
            .then_with(|| a.rank_lower.cmp(&b.rank_lower))
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use bo_domain::{ConfidenceInterval, PairedComparison, SubjectSummary};

    fn subj(id: &str, rate: f64) -> SubjectSummary {
        SubjectSummary {
            subject_id: id.into(),
            model_version: "1.0".into(),
            total_executions: 100,
            unique_tasks: 100,
            passed_executions: (rate * 100.0) as usize,
            hard_pass_rate: rate,
            pass_at_k: vec![],
            mean_partial_credit: rate,
            mean_edit_quality: rate,
            mean_rubric_score: None,
            inter_seed_variance: 0.0,
            total_prompt_tokens: 1000,
            total_completion_tokens: 500,
            total_cost_usd: None,
            mean_wall_time_ms: 10.0,
            p95_wall_time_ms: 15,
            refusal_counts: BTreeMap::new(),
            error_counts: BTreeMap::new(),
            false_completion_count: 0,
            domain_pass_rates: BTreeMap::new(),
        }
    }

    #[test]
    fn separates_significant_rank_gap_from_tied_subjects() {
        let sum = CampaignSummary {
            schema_version: "1".into(),
            campaign_id: "c1".into(),
            suite_id: "s1".into(),
            split: "held_out".into(),
            generated_utc: "2026-06-20T00:00:00Z".into(),
            total_tasks: 100,
            total_executions: 200,
            subjects: vec![subj("a", 0.90), subj("b", 0.60)],
            paired_comparisons: vec![PairedComparison {
                subject_a: "a".into(),
                subject_b: "b".into(),
                paired_task_count: 100,
                a_only_wins: 32,
                b_only_wins: 2,
                both_pass: 58,
                both_fail: 8,
                rate_delta_a_minus_b: 0.30,
                bootstrap_delta_ci: ConfidenceInterval {
                    lower: 0.2,
                    upper: 0.4,
                    confidence_level: 0.95,
                    method: "bootstrap".into(),
                },
                mcnemar_chi2: 24.7,
                mcnemar_p_value: 0.00001,
                preference_ordering_differs: false,
            }],
            mean_mutation_score: 0.95,
            human_calibration: None,
            leakage_passed: true,
        };
        let sep = compute_leaderboard_separation(&sum);
        assert_eq!(sep.len(), 1);
        assert_eq!(sep[0].rank_higher, 1);
        assert_eq!(
            sep[0].separation_tier,
            SeparationTier::StatisticallyDistinct
        );
    }
}
