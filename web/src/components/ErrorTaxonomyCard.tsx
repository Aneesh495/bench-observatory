import React from "react";
import type { SubjectCapabilityProfile } from "../types/observatory";

interface Props {
  profiles: SubjectCapabilityProfile[];
}

export const ErrorTaxonomyCard: React.FC<Props> = ({ profiles }) => {
  const aggregate: Record<string, number> = {};
  for (const p of profiles) {
    for (const [cat, count] of Object.entries(p.top_error_categories)) {
      aggregate[cat] = (aggregate[cat] ?? 0) + count;
    }
  }
  const entries = Object.entries(aggregate).sort((a, b) => b[1] - a[1]);
  const totalErrs = entries.reduce((acc, [, v]) => acc + v, 0);

  return (
    <div className="panel">
      <div className="panel-head">
        <div>
          <h3 className="panel-title">Non-Passing Outcome Error Taxonomy</h3>
          <div className="kpi-sub">
            Aggregated across all evaluated subjects ({totalErrs} categorized failures/refusals)
          </div>
        </div>
      </div>
      {entries.length === 0 ? (
        <div className="kpi-sub">Zero non-passing category records recorded.</div>
      ) : (
        <table className="data-table">
          <thead>
            <tr>
              <th>Error Category</th>
              <th>Occurrences</th>
              <th>Share of Errors</th>
            </tr>
          </thead>
          <tbody>
            {entries.map(([cat, count]) => (
              <tr key={cat}>
                <td className="mono">{cat}</td>
                <td className="mono">{count}</td>
                <td className="mono">
                  {totalErrs > 0 ? `${((count / totalErrs) * 100).toFixed(1)}%` : "0.0%"}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </div>
  );
};
