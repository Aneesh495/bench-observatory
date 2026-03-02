import React from "react";
import type { SubjectSummary } from "../types/observatory";

const DOMAINS = [
  "code_creation",
  "repo_patch",
  "structured_output",
  "source_retrieval",
  "long_context",
];

interface Props {
  subjects: SubjectSummary[];
}

export const DomainMatrixChart: React.FC<Props> = ({ subjects }) => {
  return (
    <div style={{ overflowX: "auto" }}>
      <table className="data-table">
        <thead>
          <tr>
            <th>Subject</th>
            {DOMAINS.map((d) => (
              <th key={d}>{d.replace("_", " ")}</th>
            ))}
          </tr>
        </thead>
        <tbody>
          {subjects.map((s) => (
            <tr key={s.subject_id}>
              <td className="mono">{s.subject_id}</td>
              {DOMAINS.map((d) => {
                const val = s.domain_pass_rates[d];
                if (val === undefined) {
                  return (
                    <td key={d} className="mono" style={{ color: "var(--text-muted)" }}>
                      n/a
                    </td>
                  );
                }
                const pct = (val * 100).toFixed(1);
                const bg =
                  val >= 0.8
                    ? "rgba(34, 197, 94, 0.22)"
                    : val >= 0.5
                      ? "rgba(56, 189, 248, 0.18)"
                      : "rgba(239, 68, 68, 0.18)";
                return (
                  <td key={d}>
                    <span
                      className="mono"
                      style={{
                        display: "inline-block",
                        padding: "3px 8px",
                        borderRadius: "4px",
                        background: bg,
                      }}
                    >
                      {pct}%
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
