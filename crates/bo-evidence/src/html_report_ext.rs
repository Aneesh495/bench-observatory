use bo_domain::AcceptanceGateReport;

fn html_esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Renders an HTML section card summarizing G01..G06 acceptance gate thresholds and pass/fail state
/// for embedding into portable standalone reports.
pub fn render_gates_html_section(report: &AcceptanceGateReport) -> String {
    let mut rows = String::new();
    for g in &report.gates {
        let badge = if g.passed {
            "<span style=\"color:#22c55e;font-weight:700\">PASS</span>"
        } else {
            "<span style=\"color:#ef4444;font-weight:700\">FAIL</span>"
        };
        rows.push_str(&format!(
            "<tr><td><code>{}</code></td><td>{}</td><td>{}</td><td><code>{}</code></td><td>{}</td><td>{}</td></tr>\n",
            html_esc(&g.gate_id),
            badge,
            html_esc(&g.title),
            html_esc(&g.observed_metric),
            html_esc(&g.threshold_requirement),
            html_esc(&g.detail),
        ));
    }
    format!(
        "<section class=\"panel\"><h2>Acceptance Gates ({}/{} passed)</h2><table><thead><tr><th>Gate</th><th>State</th><th>Title</th><th>Observed</th><th>Threshold</th><th>Detail</th></tr></thead><tbody>{}</tbody></table></section>",
        report.gates_passed, report.gates_total, rows
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use bo_domain::GateCheckItem;

    #[test]
    fn escapes_html_and_renders_gate_rows() {
        let rep = AcceptanceGateReport {
            schema_version: "bo.gates.v1".into(),
            campaign_id: "c1".into(),
            suite_id: "s1".into(),
            evaluated_utc: "2026-06-20T00:00:00Z".into(),
            all_gates_passed: true,
            gates_passed: 1,
            gates_total: 1,
            gates: vec![GateCheckItem {
                gate_id: "G01".into(),
                title: "Suite <scale>".into(),
                passed: true,
                observed_metric: ">= 200".into(),
                threshold_requirement: ">= 200".into(),
                detail: "ok & clean".into(),
            }],
        };
        let html = render_gates_html_section(&rep);
        assert!(html.contains("&lt;scale&gt;"));
        assert!(html.contains("ok &amp; clean"));
        assert!(html.contains("PASS"));
    }
}
