import React from "react";
import type { TaskSubjectMatrix } from "../types/observatory";

interface Props {
  matrix: TaskSubjectMatrix | null;
}

export const DomainHeatmapChart: React.FC<Props> = ({ matrix }) => {
  if (!matrix || matrix.rows.length === 0) {
    return <div className="kpi-sub">No task-by-subject matrix loaded.</div>;
  }

  return (
    <div style={{ maxHeight: 360, overflow: "auto" }}>
      <table className="data-table">
        <thead>
          <tr>
            <th>Task ID</th>
            <th>Domain</th>
            {matrix.subjects.map((sid) => (
              <th key={sid}>{sid}</th>
            ))}
          </tr>
        </thead>
        <tbody>
          {matrix.rows.slice(0, 100).map((row) => (
            <tr key={row.task_id}>
              <td className="mono">{row.task_id}</td>
              <td className="mono">{row.domain}</td>
              {row.pass_fractions.map((frac, idx) => {
                if (frac === null) {
                  return (
                    <td key={idx} className="mono" style={{ color: "var(--text-muted)" }}>
                      -
                    </td>
                  );
                }
                const bg =
                  frac >= 0.99
                    ? "rgba(34, 197, 94, 0.25)"
                    : frac > 0
                      ? "rgba(245, 158, 11, 0.25)"
                      : "rgba(239, 68, 68, 0.22)";
                return (
                  <td key={idx}>
                    <span
                      className="mono"
                      style={{
                        display: "inline-block",
                        padding: "2px 7px",
                        borderRadius: "4px",
                        background: bg,
                      }}
                    >
                      {(frac * 100).toFixed(0)}%
                    </span>
                  </td>
                );
              })}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
};
