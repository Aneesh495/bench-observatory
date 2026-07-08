import React from "react";
import type {
  CampaignBundlePayload,
  PortfolioMatrixReport,
  RecoveryReport,
} from "../types/observatory";
import { MutationMatrixChart } from "../charts/MutationMatrixChart";
import { LatencyPercentileChart } from "../charts/LatencyPercentileChart";

interface Props {
  matrix: PortfolioMatrixReport | null;
  bundle: CampaignBundlePayload | null;
  recovery: RecoveryReport | null;
  onRefreshMatrix: () => void;
  onRecoverActive: () => void;
  busy: boolean;
}

export const PortfolioMatrixView: React.FC<Props> = ({
  matrix,
  bundle,
  recovery,
  onRefreshMatrix,
  onRecoverActive,
  busy,
}) => {
  const subjects = bundle?.summary.subjects ?? [];

  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 16 }}>
      <div className="grid-2">
        <div className="panel">
          <MutationMatrixChart subjects={subjects} />
        </div>
        <div className="panel">
          <LatencyPercentileChart subjects={subjects} />
        </div>
      </div>

      <div className="panel">
        <div className="panel-head">
          <div>
            <h2 className="panel-title">Longitudinal Portfolio Campaign Matrix</h2>
            <div className="kpi-sub">
              Cross-campaign pass rate trajectory, baseline uplift, and false-completion telemetry
            </div>
          </div>
          <div style={{ display: "flex", gap: 8 }}>
            <button className="btn" disabled={busy} onClick={onRefreshMatrix}>
              Refresh Matrix
            </button>
            <button className="btn primary" disabled={busy || !bundle} onClick={onRecoverActive}>
              Audit & Recover Active JSONL
            </button>
          </div>
        </div>

        {recovery && (
          <div className="banner info" style={{ marginBottom: 12 }}>
            Bundle `{recovery.bundle_dir}`: {recovery.valid_executions} executions,{" "}
            {recovery.corrupted_execution_lines} corrupted execution lines,{" "}
            {recovery.valid_verdicts} verdicts, checkpoint synced = {String(recovery.checkpoint_synced)}
          </div>
        )}

        {!matrix || matrix.rows.length === 0 ? (
          <div className="kpi-sub">No persisted campaigns discovered under evidence root yet.</div>
        ) : (
          <table className="data-table">
            <thead>
              <tr>
                <th>Directory</th>
                <th>Campaign ID</th>
                <th>Split</th>
                <th>Tasks</th>
                <th>Executions</th>
                <th>Top Subject</th>
                <th>Best Pass%</th>
                <th>Baseline%</th>
                <th>Uplift</th>
                <th>False Comp</th>
              </tr>
            </thead>
            <tbody>
              {matrix.rows.map((r) => (
                <tr key={r.campaign_dir}>
                  <td className="mono">{r.campaign_dir}</td>
                  <td className="mono">{r.campaign_id}</td>
                  <td><span className="pill ok">{r.split}</span></td>
                  <td className="mono">{r.total_tasks}</td>
                  <td className="mono">{r.total_executions}</td>
                  <td className="mono">{r.best_subject}</td>
                  <td className="mono">{(r.best_pass_rate * 100).toFixed(2)}%</td>
                  <td className="mono">{(r.baseline_pass_rate * 100).toFixed(2)}%</td>
                  <td className="mono">+{(r.uplift_over_baseline * 100).toFixed(2)}%</td>
                  <td className="mono">{r.total_false_completions}</td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </div>
    </div>
  );
};
