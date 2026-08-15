import React from "react";
import type { SubjectCapabilityProfile } from "../types/observatory";

interface Props {
  profiles: SubjectCapabilityProfile[];
}

export const SubjectErrorMixChart: React.FC<Props> = ({ profiles }) => {
  const width = 560;
  const rowH = 32;
  const pad = { top: 24, right: 48, bottom: 24, left: 175 };
  const height = pad.top + pad.bottom + Math.max(1, profiles.length) * rowH;
  const plotW = width - pad.left - pad.right;

  if (profiles.length === 0) {
    return <div className="kpi-sub">No subject error distribution available.</div>;
  }

  return (
    <svg viewBox={`0 0 ${width} ${height}`} style={{ width: "100%", height: "auto" }}>
      <text x={pad.left} y={14} fill="#9fb0c3" fontSize="11" fontFamily="monospace">
        Refusal F1 Score per Subject (%)
      </text>
      {profiles.map((p, idx) => {
        const y = pad.top + idx * rowH;
        const w = Math.max(2, p.refusal.f1 * plotW);
        return (
          <g key={p.subject_id}>
            <text
              x={pad.left - 8}
              y={y + 15}
              textAnchor="end"
              fill="#e6edf5"
              fontSize="11"
              fontFamily="monospace"
            >
              {p.subject_id}
            </text>
            <rect x={pad.left} y={y + 4} width={w} height="13" fill="#22c55e" rx="2" />
            <text
              x={pad.left + w + 6}
              y={y + 15}
              fill="#9fb0c3"
              fontSize="10"
              fontFamily="monospace"
            >
              {(p.refusal.f1 * 100).toFixed(0)}%
            </text>
          </g>
        );
      })}
    </svg>
  );
};
