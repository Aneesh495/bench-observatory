import React from "react";
import type { CampaignBundlePayload } from "../types/observatory";
import { PassAtKChart } from "../charts/PassAtKChart";
import { DomainMatrixChart } from "../charts/DomainMatrixChart";
import { TokenCostBreakdownChart } from "../charts/TokenCostBreakdownChart";

interface Props {
  bundle: CampaignBundlePayload | null;
  onRunCampaign: (split: "dev" | "held_out") => void;
  onExport: () => void;
  busy: boolean;
}

export const OverviewView: React.FC<Props> = ({
  bundle,
  onRunCampaign,
  onExport,
  busy,
}) => {
  if (!bundle) {
    return (
      <div className="panel">
        <div className="panel-head">
          <h2 className="panel-title">No Campaign Bundle Loaded</h2>
          <div style={{ display: "flex", gap: 8 }}>
            <button className="btn primary" disabled={busy} onClick={() => onRunCampaign("dev")}>
              Run Dev Campaign
            </button>
            <button className="btn" disabled={busy} onClick={() => onRunCampaign("held_out")}>
              Run Held-Out Acceptance
            </button>
          </div>
        </div>
        <p className="kpi-sub">
          Select an existing campaign from the top bar or launch a fresh dev or held-out campaign.
        </p>
      </div>
    );
  }

  const { summary, leakage, manifest, verification } = bundle;

  return (
    <>
      <div className="grid-4">
        <div className="panel">
          <div className="kpi-label">Evaluated Tasks</div>
          <div className="kpi-value">{summary.total_tasks}</div>
          <div className="kpi-sub">
            split={summary.split} | execs={summary.total_executions}
          </div>
        </div>
        <div className="panel">
          <div className="kpi-label">Mean Mutation Coverage</div>
          <div className="kpi-value">{(summary.mean_mutation_score * 100).toFixed(1)}%</div>
          <div className="kpi-sub">independent test discrimination</div>
        </div>
        <div className="panel">
          <div className="kpi-label">Leakage & Cutoff Gate</div>
          <div className="kpi-value" style={{ color: leakage.passed ? "var(--pass)" : "var(--fail)" }}>
            {leakage.passed ? "CLEAN" : "VIOLATION"}
          </div>
          <div className="kpi-sub">
            exact={leakage.exact_duplicates} held_out_leaks={leakage.held_out_leaks}
          </div>
        </div>
        <div className="panel">
          <div className="kpi-label">Independent Verification</div>
          <div
            className="kpi-value"
            style={{
              color: verification?.passed
                ? "var(--pass)"
                : verification === null
                  ? "var(--warn)"
                  : "var(--fail)",
            }}
          >
            {verification === null ? "PENDING" : verification.passed ? "VERIFIED" : "FAILED"}
          </div>
          <div className="kpi-sub">
            merkle={manifest.suite_merkle_root.slice(0, 12)}...
          </div>
        </div>
      </div>

      <div className="panel">
        <div className="panel-head">
          <h2 className="panel-title">Four-Track Subject Leaderboard</h2>
          <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
            <button className="btn" disabled={busy} onClick={() => onRunCampaign("dev")}>
              Run Dev Campaign
            </button>
            <button className="btn primary" disabled={busy} onClick={() => onRunCampaign("held_out")}>
              Run Held-Out Campaign
            </button>
            <button className="btn" disabled={busy} onClick={onExport}>
              Export Provenance JSON
            </button>
          </div>
        </div>
        <div style={{ overflowX: "auto" }}>
          <table className="data-table">
            <thead>
              <tr>
                <th>Subject</th>
                <th>Hard Pass Rate</th>
                <th>pass@1 (95% CI)</th>
                <th>Partial Credit</th>
                <th>Edit Quality</th>
                <th>Rubric Judge</th>
                <th>Seed Variance</th>
                <th>Tokens (In / Out)</th>
                <th>Cost (USD)</th>
                <th>Mean / p95 (ms)</th>
                <th>False Completions</th>
              </tr>
            </thead>
            <tbody>
              {summary.subjects.map((s) => {
                const p1 = s.pass_at_k.find((p) => p.k === 1);
                return (
                  <tr key={s.subject_id}>
                    <td>
                      <div className="mono" style={{ fontWeight: 600 }}>{s.subject_id}</div>
                      <div className="kpi-sub">v{s.model_version}</div>
                    </td>
                    <td className="mono">
                      {(s.hard_pass_rate * 100).toFixed(1)}% ({s.passed_executions}/{s.total_executions})
                    </td>
                    <td className="mono">
                      {p1
                        ? `${(p1.estimate * 100).toFixed(1)}% [${(p1.ci.lower * 100).toFixed(1)}, ${(p1.ci.upper * 100).toFixed(1)}]`
                        : "n/a"}
                    </td>
                    <td className="mono">{s.mean_partial_credit.toFixed(3)}</td>
                    <td className="mono">{s.mean_edit_quality.toFixed(3)}</td>
                    <td className="mono">
                      {s.mean_rubric_score !== null ? s.mean_rubric_score.toFixed(3) : "n/a"}
                    </td>
                    <td className="mono">{s.inter_seed_variance.toFixed(4)}</td>
                    <td className="mono">
                      {s.total_prompt_tokens.toLocaleString()} / {s.total_completion_tokens.toLocaleString()}
                    </td>
                    <td className="mono">
                      {s.total_cost_usd !== null ? `$${s.total_cost_usd.toFixed(4)}` : "unknown"}
                    </td>
                    <td className="mono">
                      {s.mean_wall_time_ms.toFixed(1)} / {s.p95_wall_time_ms}
                    </td>
                    <td className="mono" style={{ color: s.false_completion_count > 0 ? "var(--fail)" : "inherit" }}>
                      {s.false_completion_count}
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      </div>

      <div className="grid-2">
        <div className="panel">
          <div className="panel-head">
            <h2 className="panel-title">Unbiased pass@k Scaling (95% CI)</h2>
          </div>
          <PassAtKChart subjects={summary.subjects} />
        </div>
        <div className="panel">
          <div className="panel-head">
            <h2 className="panel-title">Domain Correctness Matrix</h2>
          </div>
          <DomainMatrixChart subjects={summary.subjects} />
          {summary.human_calibration && (
            <div className="banner info" style={{ marginTop: 12 }}>
              <strong>Human Calibration ({summary.human_calibration.calibration_set_id}):</strong>{" "}
              agreement={(summary.human_calibration.pairwise_agreement_rate * 100).toFixed(1)}%,
              Cohen kappa={summary.human_calibration.cohens_kappa.toFixed(3)},
              Spearman rho={summary.human_calibration.spearman_rho.toFixed(3)},
              MAE={summary.human_calibration.mean_absolute_error.toFixed(3)}
            </div>
          )}
        </div>
      </div>

      <div className="panel">
        <div className="panel-head">
          <h2 className="panel-title">Prompt vs Completion Token Footprint</h2>
          <a className="btn" href={`/api/campaigns/${encodeURIComponent(bundle.dir_name)}/report.html`} target="_blank" rel="noreferrer">
            Open HTML Report
          </a>
        </div>
        <TokenCostBreakdownChart subjects={summary.subjects} />
      </div>
    </>
  );
};
