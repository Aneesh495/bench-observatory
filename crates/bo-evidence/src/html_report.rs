use std::fmt::Write;
use std::fs;
use std::path::Path;

use bo_domain::{BoError, BoResult, CampaignSummary, ReproducibilityManifest, VerificationReport};

/// Renders a standalone, zero-external-dependency HTML observability report for an
/// evaluated campaign bundle, embedding summary tables, pass@k confidence bounds,
/// and independent verification results.
pub fn render_standalone_html_report(
    summary: &CampaignSummary,
    manifest: &ReproducibilityManifest,
    verification: Option<&VerificationReport>,
) -> String {
    let mut html = String::with_capacity(8192);
    let _ = writeln!(
        html,
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>Bench Observatory Report: {}</title>",
        escape_html(&summary.campaign_id)
    );
    html.push_str(
        "<style>body{font-family:system-ui,-apple-system,sans-serif;background:#0b0f14;color:#e6edf5;margin:32px auto;max-width:1120px;padding:0 20px;line-height:1.5}\
        h1,h2{margin:0 0 12px}table{width:100%;border-collapse:collapse;margin:16px 0 28px;font-size:14px}\
        th,td{padding:8px 10px;border-bottom:1px solid #253142;text-align:left;font-family:ui-monospace,monospace}\
        th{color:#8fa3bc;font-size:12px;text-transform:uppercase}.badge{padding:2px 8px;border-radius:12px;font-size:12px}\
        .ok{background:rgba(34,197,94,0.18);color:#86efac}.fail{background:rgba(239,68,68,0.18);color:#fca5a5}\
        .card{background:#161e29;border:1px solid #253142;border-radius:8px;padding:14px 18px;margin-bottom:18px}</style></head><body>",
    );
    let _ = writeln!(
        html,
        "<h1>Bench Observatory Report: {}</h1>",
        escape_html(&summary.campaign_id)
    );
    let _ = writeln!(
        html,
        "<div class=\"card\"><strong>Suite:</strong> {} (split={}) | <strong>Tasks:</strong> {} | <strong>Executions:</strong> {} | <strong>Merkle Root:</strong> <code>{}</code> | <strong>Leakage Clean:</strong> {}</div>",
        escape_html(&summary.suite_id),
        escape_html(&summary.split),
        summary.total_tasks,
        summary.total_executions,
        escape_html(&manifest.suite_merkle_root),
        summary.leakage_passed
    );

    html.push_str("<h2>Subject Results</h2><table><thead><tr><th>Subject</th><th>Pass Rate</th><th>pass@1 (95% CI)</th><th>Partial</th><th>Tokens</th><th>Mean Wall (ms)</th><th>False Completions</th></tr></thead><tbody>");
    for s in &summary.subjects {
        let p1 = s
            .pass_at_k
            .first()
            .map(|p| {
                format!(
                    "{:.1}% [{:.1}%, {:.1}%]",
                    p.estimate * 100.0,
                    p.ci.lower * 100.0,
                    p.ci.upper * 100.0
                )
            })
            .unwrap_or_else(|| "n/a".to_string());
        let _ = writeln!(
            html,
            "<tr><td>{}</td><td>{:.1}% ({}/{})</td><td>{}</td><td>{:.3}</td><td>{}/{}</td><td>{:.1}</td><td>{}</td></tr>",
            escape_html(&s.subject_id),
            s.hard_pass_rate * 100.0,
            s.passed_executions,
            s.total_executions,
            escape_html(&p1),
            s.mean_partial_credit,
            s.total_prompt_tokens,
            s.total_completion_tokens,
            s.mean_wall_time_ms,
            s.false_completion_count
        );
    }
    html.push_str("</tbody></table>");

    if let Some(ver) = verification {
        let badge = if ver.passed { "ok" } else { "fail" };
        let _ = writeln!(
            html,
            "<h2>Independent Verification <span class=\"badge {badge}\">{}</span></h2><table><thead><tr><th>Check</th><th>Status</th><th>Detail</th></tr></thead><tbody>",
            if ver.passed { "PASSED" } else { "FAILED" }
        );
        for c in &ver.checks {
            let cb = if c.passed { "ok" } else { "fail" };
            let _ = writeln!(
                html,
                "<tr><td>{}</td><td><span class=\"badge {cb}\">{}</span></td><td>{}</td></tr>",
                escape_html(&c.check_name),
                if c.passed { "PASS" } else { "FAIL" },
                escape_html(&c.detail)
            );
        }
        html.push_str("</tbody></table>");
    }
    html.push_str("</body></html>");
    html
}

/// Reads bundle artifacts and writes a portable HTML report to `out_path`.
pub fn export_bundle_html_report(bundle_dir: &Path, out_path: &Path) -> BoResult<()> {
    let summary: CampaignSummary = serde_json::from_str(
        &fs::read_to_string(bundle_dir.join("summary.json")).map_err(|source| BoError::Io {
            context: "read summary.json".to_string(),
            source,
        })?,
    )
    .map_err(|source| BoError::Serialization {
        context: "decode summary.json".to_string(),
        source,
    })?;
    let manifest: ReproducibilityManifest = serde_json::from_str(
        &fs::read_to_string(bundle_dir.join("reproducibility_manifest.json")).map_err(
            |source| BoError::Io {
                context: "read reproducibility_manifest.json".to_string(),
                source,
            },
        )?,
    )
    .map_err(|source| BoError::Serialization {
        context: "decode reproducibility_manifest.json".to_string(),
        source,
    })?;
    let verification: Option<VerificationReport> =
        fs::read_to_string(bundle_dir.join("verification_report.json"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok());
    let html = render_standalone_html_report(&summary, &manifest, verification.as_ref());
    fs::write(out_path, html).map_err(|source| BoError::Io {
        context: format!("write {}", out_path.display()),
        source,
    })?;
    Ok(())
}

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
