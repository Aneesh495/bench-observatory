use bo_domain::CampaignSummary;
use serde::{Deserialize, Serialize};

/// Non-dominated cost-quality efficiency summary for a single subject.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParetoEfficiencyRow {
    pub subject_id: String,
    pub pass_rate: f64,
    pub cost_usd: Option<f64>,
    pub tokens_per_pass: f64,
    pub pareto_optimal: bool,
    pub dominated_by: Vec<String>,
}

/// Evaluates Pareto frontier dominance across subjects comparing `(cost_or_tokens, hard_pass_rate)`.
pub fn evaluate_pareto_efficiency(summary: &CampaignSummary) -> Vec<ParetoEfficiencyRow> {
    let mut rows = Vec::with_capacity(summary.subjects.len());

    for s in &summary.subjects {
        let my_tokens = (s.total_prompt_tokens + s.total_completion_tokens) as f64;
        let my_cost = s.total_cost_usd.unwrap_or(my_tokens * 1e-6);
        let my_rate = s.hard_pass_rate;
        let tok_per_pass = if s.passed_executions > 0 {
            my_tokens / s.passed_executions as f64
        } else {
            my_tokens
        };

        let mut dom_by = Vec::new();
        for other in &summary.subjects {
            if other.subject_id == s.subject_id {
                continue;
            }
            let o_tok = (other.total_prompt_tokens + other.total_completion_tokens) as f64;
            let o_cost = other.total_cost_usd.unwrap_or(o_tok * 1e-6);
            let o_rate = other.hard_pass_rate;

            if o_cost <= my_cost && o_rate >= my_rate && (o_cost < my_cost || o_rate > my_rate) {
                dom_by.push(other.subject_id.clone());
            }
        }

        rows.push(ParetoEfficiencyRow {
            subject_id: s.subject_id.clone(),
            pass_rate: my_rate,
            cost_usd: s.total_cost_usd,
            tokens_per_pass: tok_per_pass,
            pareto_optimal: dom_by.is_empty(),
            dominated_by: dom_by,
        });
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use bo_domain::SubjectSummary;
    use std::collections::BTreeMap;

    fn subj(id: &str, rate: f64, cost: f64) -> SubjectSummary {
        SubjectSummary {
            subject_id: id.into(),
            model_version: "v1".into(),
            total_executions: 10,
            unique_tasks: 10,
            passed_executions: (rate * 10.0) as usize,
            hard_pass_rate: rate,
            pass_at_k: vec![],
            mean_partial_credit: rate,
            mean_edit_quality: rate,
            mean_rubric_score: None,
            inter_seed_variance: 0.0,
            total_prompt_tokens: 1000,
            total_completion_tokens: 500,
            total_cost_usd: Some(cost),
            mean_wall_time_ms: 10.0,
            p95_wall_time_ms: 20,
            refusal_counts: BTreeMap::new(),
            error_counts: BTreeMap::new(),
            false_completion_count: 0,
            domain_pass_rates: BTreeMap::new(),
        }
    }

    #[test]
    fn frontier_identifies_strictly_dominated_subjects() {
        let sum = CampaignSummary {
            schema_version: "1".into(),
            campaign_id: "c1".into(),
            suite_id: "s1".into(),
            split: "held_out".into(),
            generated_utc: "2026-06-01T00:00:00Z".into(),
            total_tasks: 10,
            total_executions: 30,
            subjects: vec![
                subj("cheap-good", 0.9, 1.0),
                subj("expensive-worse", 0.5, 5.0),
                subj("best-pricey", 0.98, 3.0),
            ],
            paired_comparisons: vec![],
            mean_mutation_score: 0.95,
            human_calibration: None,
            leakage_passed: true,
        };
        let rows = evaluate_pareto_efficiency(&sum);
        assert!(rows[0].pareto_optimal);
        assert!(!rows[1].pareto_optimal);
        assert_eq!(rows[1].dominated_by, vec!["cheap-good", "best-pricey"]);
        assert!(rows[2].pareto_optimal);
    }
}
