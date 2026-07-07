use bo_domain::{AcceptanceGateReport, CampaignSummary};
use bo_evidence::PortfolioMatrixReport;

/// Formats a fixed-width plain-text summary table for `CampaignSummary`.
pub fn format_campaign_table(summary: &CampaignSummary) -> String {
    let mut lines = Vec::new();
    lines.push(format!(
        "Campaign: {} | Suite: {} | Split: {} | Tasks: {} | Executions: {}",
        summary.campaign_id,
        summary.suite_id,
        summary.split,
        summary.total_tasks,
        summary.total_executions
    ));
    lines.push(format!(
        "{:<22} {:>8} {:>9} {:>9} {:>8} {:>10} {:>10} {:>7}",
        "Subject", "Version", "PassRate", "MeanMS", "Tokens", "CostUSD", "FalseComp", "Seeds"
    ));
    lines.push("-".repeat(92));
    for s in &summary.subjects {
        let cost_s = s
            .total_cost_usd
            .map(|c| format!("${c:.4}"))
            .unwrap_or_else(|| "unknown".to_string());
        lines.push(format!(
            "{:<22} {:>8} {:>8.2}% {:>9.1} {:>8} {:>10} {:>10} {:>7.4}",
            s.subject_id,
            s.model_version,
            s.hard_pass_rate * 100.0,
            s.mean_wall_time_ms,
            s.total_prompt_tokens + s.total_completion_tokens,
            cost_s,
            s.false_completion_count,
            s.inter_seed_variance,
        ));
    }
    lines.join("\n")
}

/// Formats a plain-text G01..G06 acceptance gate report table.
pub fn format_gates_table(report: &AcceptanceGateReport) -> String {
    let mut lines = Vec::new();
    lines.push(format!(
        "Acceptance Gates: {}/{} passed (overall={})",
        report.gates_passed, report.gates_total, report.all_gates_passed
    ));
    lines.push(format!(
        "{:<6} {:<6} {:<36} {:<24}",
        "Gate", "State", "Title", "Observed"
    ));
    lines.push("-".repeat(82));
    for g in &report.gates {
        lines.push(format!(
            "{:<6} {:<6} {:<36} {:<24}",
            g.gate_id,
            if g.passed { "PASS" } else { "FAIL" },
            &g.title.chars().take(35).collect::<String>(),
            &g.observed_metric.chars().take(23).collect::<String>()
        ));
    }
    lines.join("\n")
}

/// Formats a cross-campaign portfolio trend table.
pub fn format_portfolio_matrix_table(matrix: &PortfolioMatrixReport) -> String {
    let mut lines = Vec::new();
    lines.push(format!(
        "Portfolio Matrix ({} campaigns under {})",
        matrix.campaigns_scanned, matrix.evidence_root
    ));
    lines.push(format!(
        "{:<24} {:<10} {:>6} {:>7} {:<20} {:>8} {:>8}",
        "Directory", "Split", "Tasks", "Runs", "BestSubject", "BestPct", "Uplift"
    ));
    lines.push("-".repeat(92));
    for row in &matrix.rows {
        lines.push(format!(
            "{:<24} {:<10} {:>6} {:>7} {:<20} {:>7.2}% {:>+7.2}%",
            row.campaign_dir,
            row.split,
            row.total_tasks,
            row.total_executions,
            row.best_subject,
            row.best_pass_rate * 100.0,
            row.uplift_over_baseline * 100.0
        ));
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use bo_domain::GateCheckItem;

    #[test]
    fn formats_gates_table_cleanly() {
        let rep = AcceptanceGateReport {
            schema_version: "bo.gates.v1".to_string(),
            campaign_id: "c1".to_string(),
            suite_id: "s1".to_string(),
            evaluated_utc: "2026-06-10T00:00:00Z".to_string(),
            all_gates_passed: true,
            gates_passed: 1,
            gates_total: 1,
            gates: vec![GateCheckItem {
                gate_id: "G01".to_string(),
                title: "Held-out suite scale".to_string(),
                passed: true,
                observed_metric: "510 held_out".to_string(),
                threshold_requirement: ">= 200".to_string(),
                detail: "ok".to_string(),
            }],
        };
        let txt = format_gates_table(&rep);
        assert!(txt.contains("G01"));
        assert!(txt.contains("PASS"));
    }
}
