use bo_domain::SubjectSummary;
use serde::{Deserialize, Serialize};

/// Cost-efficiency and latency trade-off profile for one model subject.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParetoPoint {
    pub subject_id: String,
    pub pass_at_1: f64,
    pub total_cost_usd: f64,
    pub mean_wall_time_ms: f64,
    pub tokens_per_resolved_task: Option<f64>,
    pub cost_per_resolved_task_usd: Option<f64>,
    pub cost_pareto_optimal: bool,
    pub latency_pareto_optimal: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParetoReport {
    pub points: Vec<ParetoPoint>,
    pub cost_frontier_ids: Vec<String>,
    pub latency_frontier_ids: Vec<String>,
}

/// Computes cost-vs-accuracy and latency-vs-accuracy Pareto frontiers across subjects.
pub fn analyze_pareto_frontier(subjects: &[SubjectSummary]) -> ParetoReport {
    let mut points: Vec<ParetoPoint> = subjects
        .iter()
        .map(|s| {
            let p1 = s
                .pass_at_k
                .first()
                .map(|p| p.estimate)
                .unwrap_or(s.hard_pass_rate);
            let total_tokens = s.total_prompt_tokens + s.total_completion_tokens;
            let cost = s.total_cost_usd.unwrap_or(0.0);
            let tokens_per_resolved = if s.passed_executions > 0 {
                Some(total_tokens as f64 / s.passed_executions as f64)
            } else {
                None
            };
            let cost_per_resolved = if s.passed_executions > 0 && s.total_cost_usd.is_some() {
                Some(cost / s.passed_executions as f64)
            } else {
                None
            };
            ParetoPoint {
                subject_id: s.subject_id.clone(),
                pass_at_1: p1,
                total_cost_usd: cost,
                mean_wall_time_ms: s.mean_wall_time_ms,
                tokens_per_resolved_task: tokens_per_resolved,
                cost_per_resolved_task_usd: cost_per_resolved,
                cost_pareto_optimal: false,
                latency_pareto_optimal: false,
            }
        })
        .collect();

    for i in 0..points.len() {
        let mut dominated_cost = false;
        let mut dominated_lat = false;
        for j in 0..points.len() {
            if i == j {
                continue;
            }
            if points[j].pass_at_1 >= points[i].pass_at_1
                && points[j].total_cost_usd <= points[i].total_cost_usd
                && (points[j].pass_at_1 > points[i].pass_at_1
                    || points[j].total_cost_usd < points[i].total_cost_usd)
            {
                dominated_cost = true;
            }
            if points[j].pass_at_1 >= points[i].pass_at_1
                && points[j].mean_wall_time_ms <= points[i].mean_wall_time_ms
                && (points[j].pass_at_1 > points[i].pass_at_1
                    || points[j].mean_wall_time_ms < points[i].mean_wall_time_ms)
            {
                dominated_lat = true;
            }
        }
        points[i].cost_pareto_optimal = !dominated_cost;
        points[i].latency_pareto_optimal = !dominated_lat;
    }

    let cost_frontier_ids = points
        .iter()
        .filter(|p| p.cost_pareto_optimal)
        .map(|p| p.subject_id.clone())
        .collect();
    let latency_frontier_ids = points
        .iter()
        .filter(|p| p.latency_pareto_optimal)
        .map(|p| p.subject_id.clone())
        .collect();

    ParetoReport {
        points,
        cost_frontier_ids,
        latency_frontier_ids,
    }
}
