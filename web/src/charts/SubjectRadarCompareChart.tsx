import React from "react";
import type { SubjectCapabilityProfile, TaskDomain } from "../types/observatory";

interface Props {
  profiles: SubjectCapabilityProfile[];
}

const DOMAINS: { id: TaskDomain; label: string }[] = [
  { id: "code_creation", label: "Code" },
  { id: "repo_patch", label: "Repo Patch" },
  { id: "structured_output", label: "Structured" },
  { id: "source_retrieval", label: "Retrieval" },
  { id: "long_context", label: "Long Ctx" },
];

const COLORS = ["#38bdf8", "#22c55e", "#f59e0b", "#ef4444", "#a855f7"];

export const SubjectRadarCompareChart: React.FC<Props> = ({ profiles }) => {
  const width = 560;
  const height = 240;
  const pad = { top: 28, right: 20, bottom: 48, left: 46 };
  const plotW = width - pad.left - pad.right;
  const plotH = height - pad.top - pad.bottom;

  if (profiles.length === 0) {
    return <div className="kpi-sub">No subject capability profiles available.</div>;
  }

  const groupW = plotW / DOMAINS.length;
  const barW = Math.max(8, Math.min(20, (groupW - 14) / Math.max(1, profiles.length)));

  return (
    <svg viewBox={`0 0 ${width} ${height}`} style={{ width: "100%", height: "auto" }}>
      <text x={pad.left} y={16} fill="#9fb0c3" fontSize="11" fontFamily="monospace">
        Per-Domain Pass Rate Comparison (%) Across Subjects
      </text>
      {[0, 0.25, 0.5, 0.75, 1.0].map((tick) => {
        const y = pad.top + plotH - tick * plotH;
        return (
          <g key={tick}>
            <line x1={pad.left} x2={width - pad.right} y1={y} y2={y} stroke="#233246" strokeDasharray="3,3" />
            <text x={pad.left - 6} y={y + 3} textAnchor="end" fill="#9fb0c3" fontSize="9.5" fontFamily="monospace">
              {(tick * 100).toFixed(0)}%
            </text>
          </g>
        );
      })}
      {DOMAINS.map((dom, gIdx) => {
        const gx = pad.left + gIdx * groupW + 7;
        return (
          <g key={dom.id}>
            {profiles.map((prof, sIdx) => {
              const rate = prof.domain_pass_rates[dom.id] ?? 0;
              const h = Math.max(2, rate * plotH);
              const x = gx + sIdx * barW;
              const y = pad.top + plotH - h;
              return (
                <rect
                  key={`${dom.id}-${prof.subject_id}`}
                  x={x}
                  y={y}
                  width={barW - 2}
                  height={h}
                  fill={COLORS[sIdx % COLORS.length]}
                  rx="2"
                />
              );
            })}
            <text
              x={gx + (profiles.length * barW) / 2}
              y={pad.top + plotH + 14}
              textAnchor="middle"
              fill="#e6edf5"
              fontSize="10.5"
              fontFamily="monospace"
            >
              {dom.label}
            </text>
          </g>
        );
      })}
      <g transform={`translate(${pad.left}, ${height - 10})`}>
        {profiles.slice(0, 5).map((p, idx) => (
          <g key={p.subject_id} transform={`translate(${idx * 104}, 0)`}>
            <rect x="0" y="-8" width="9" height="8" fill={COLORS[idx % COLORS.length]} />
            <text x="12" y="-1" fill="#9fb0c3" fontSize="9.5" fontFamily="monospace">
              {p.subject_id.slice(0, 12)}
            </text>
          </g>
        ))}
      </g>
    </svg>
  );
};
