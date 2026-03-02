import React from "react";
import type { CampaignSummary } from "../types/observatory";
import { PairedForestPlot } from "../charts/PairedForestPlot";

interface Props {
  summary: CampaignSummary | null;
}

export const PairedComparisonView: React.FC<Props> = ({ summary }) => {
  if (!summary) {
    return <div className="panel">Load a campaign bundle to inspect paired task comparisons.</div>;
  }

  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 16 }}>
      <div className="panel">
        <div className="panel-head">
          <h2 className="panel-title">Paired Bootstrap Delta Forest Plot (A minus B)</h2>
          <div className="kpi-sub">95% paired bootstrap confidence intervals across identical (task_id, seed) runs</div>
        </div>
        <PairedForestPlot comparisons={summary.paired_comparisons} />
      </div>

      <div className="panel">
        <div className="panel-head">
          <h2 className="panel-title">McNemar Paired Significance & Preference Ordering Matrix</h2>
        </div>
        <div style={{ overflowX: "auto" }}>
          <table className="data-table">
            <thead>
              <tr>
                <th>Pair (A vs B)</th>
                <th>Paired N</th>
                <th>Both Pass</th>
                <th>A Only</th>
                <th>B Only</th>
                <th>Both Fail</th>
                <th>Delta (A - B)</th>
                <th>95% Bootstrap CI</th>
                <th>McNemar chi2</th>
                <th>p-value</th>
                <th>Preference Divergence</th>
              </tr>
            </thead>
            <tbody>
              {summary.paired_comparisons.map((c) => (
                <tr key={`${c.subject_a}-${c.subject_b}`}>
                  <td className="mono">{c.subject_a} vs {c.subject_b}</td>
                  <td className="mono">{c.paired_task_count}</td>
                  <td className="mono">{c.both_pass}</td>
                  <td className="mono" style={{ color: "var(--pass)" }}>{c.a_only_wins}</td>
                  <td className="mono" style={{ color: "var(--fail)" }}>{c.b_only_wins}</td>
                  <td className="mono">{c.both_fail}</td>
                  <td className="mono">{(c.rate_delta_a_minus_b * 100).toFixed(2)}%</td>
                  <td className="mono">
                    [{(c.bootstrap_delta_ci.lower * 100).toFixed(2)}%, {(c.bootstrap_delta_ci.upper * 100).toFixed(2)}%]
                  </td>
                  <td className="mono">{c.mcnemar_chi2.toFixed(3)}</td>
                  <td className="mono">{c.mcnemar_p_value.toFixed(5)}</td>
                  <td>
                    {c.preference_ordering_differs ? (
                      <span className="pill warn">DIVERGES</span>
                    ) : (
                      <span className="pill ok">aligned</span>
                    )}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </div>
    </div>
  );
};
