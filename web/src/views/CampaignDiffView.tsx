import React, { useState } from "react";
import type { CampaignDiffReport, CampaignListItem } from "../types/observatory";

interface Props {
  campaigns: CampaignListItem[];
  diff: CampaignDiffReport | null;
  onCompare: (baseline: string, candidate: string) => void;
  busy: boolean;
}

export const CampaignDiffView: React.FC<Props> = ({
  campaigns,
  diff,
  onCompare,
  busy,
}) => {
  const [baseline, setBaseline] = useState(campaigns[0]?.dir_name ?? "");
  const [candidate, setCandidate] = useState(
    campaigns[campaigns.length - 1]?.dir_name ?? ""
  );

  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 16 }}>
      <div className="panel">
        <div className="panel-head">
          <h2 className="panel-title">Campaign-to-Campaign Regression Diff</h2>
          <div style={{ display: "flex", gap: 8, alignItems: "center", flexWrap: "wrap" }}>
            <select
              className="select"
              value={baseline}
              onChange={(e) => setBaseline(e.target.value)}
            >
              {campaigns.map((c) => (
                <option key={c.dir_name} value={c.dir_name}>
                  Base: {c.dir_name}
                </option>
              ))}
            </select>
            <select
              className="select"
              value={candidate}
              onChange={(e) => setCandidate(e.target.value)}
            >
              {campaigns.map((c) => (
                <option key={c.dir_name} value={c.dir_name}>
                  Cand: {c.dir_name}
                </option>
              ))}
            </select>
            <button
              className="btn primary"
              disabled={busy || !baseline || !candidate}
              onClick={() => onCompare(baseline, candidate)}
            >
              Compare Campaigns
            </button>
          </div>
        </div>
        {!diff ? (
          <div className="kpi-sub">
            Select two campaign bundles to diff task outcomes, token deltas, and cross-seed flakiness.
          </div>
        ) : (
          <>
            <div className="grid-4" style={{ marginBottom: 14 }}>
              <div className="panel">
                <div className="kpi-label">Fixed</div>
                <div className="kpi-value" style={{ color: "var(--pass)" }}>
                  {diff.fixed_count}
                </div>
              </div>
              <div className="panel">
                <div className="kpi-label">Regressed</div>
                <div className="kpi-value" style={{ color: "var(--fail)" }}>
                  {diff.regressed_count}
                </div>
              </div>
              <div className="panel">
                <div className="kpi-label">Flaky Tasks</div>
                <div className="kpi-value" style={{ color: "var(--warn)" }}>
                  {diff.flaky_task_ids.length}
                </div>
              </div>
              <div className="panel">
                <div className="kpi-label">Mean Token Delta</div>
                <div className="kpi-value">{diff.mean_token_delta.toFixed(1)}</div>
              </div>
            </div>
            <div style={{ maxHeight: 420, overflowY: "auto" }}>
              <table className="data-table">
                <thead>
                  <tr>
                    <th>Task</th>
                    <th>Subject</th>
                    <th>Seed</th>
                    <th>Outcome</th>
                    <th>Base -&gt; Cand</th>
                    <th>Token Delta</th>
                    <th>Wall Delta (ms)</th>
                  </tr>
                </thead>
                <tbody>
                  {diff.entries.slice(0, 150).map((e) => (
                    <tr key={`${e.task_id}-${e.subject_id}-${e.seed}`}>
                      <td className="mono">{e.task_id}</td>
                      <td className="mono">{e.subject_id}</td>
                      <td className="mono">{e.seed}</td>
                      <td>
                        <span
                          className={`pill ${
                            e.outcome === "fixed" || e.outcome === "persistent_pass"
                              ? "ok"
                              : e.outcome === "regressed"
                                ? "fail"
                                : "warn"
                          }`}
                        >
                          {e.outcome}
                        </span>
                      </td>
                      <td className="mono">
                        {e.baseline_status} -&gt; {e.candidate_status}
                      </td>
                      <td className="mono">{e.token_delta}</td>
                      <td className="mono">{e.wall_ms_delta}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </>
        )}
      </div>
    </div>
  );
};
