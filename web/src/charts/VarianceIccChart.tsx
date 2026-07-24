import React from "react";
import type { VarianceDecompositionReport } from "../types/observatory";

interface Props {
  reports: VarianceDecompositionReport[];
}

export const VarianceIccChart: React.FC<Props> = ({ reports }) => {
  const width = 560;
  const rowH = 34;
  const pad = { top: 24, right: 56, bottom: 28, left: 175 };
  const height = pad.top + pad.bottom + Math.max(1, reports.length) * rowH;
  const plotW = width - pad.left - pad.right;

  if (reports.length === 0) {
    return <div className="kpi-sub">No ANOVA variance decomposition available yet.</div>;
  }

  return (
    <svg viewBox={`0 0 ${width} ${height}`} style={{ width: "100%", height: "auto" }}>
      <text x={pad.left} y={14} fill="#9fb0c3" fontSize="11" fontFamily="monospace">
        Intraclass Correlation (Task Difficulty Share vs Seed Noise)
      </text>
      {reports.map((r, idx) => {
        const y = pad.top + idx * rowH;
        const iccFrac = Math.max(0, Math.min(1, r.intraclass_correlation_icc));
        const wTask = iccFrac * plotW;
        const wSeed = (1 - iccFrac) * plotW;
        return (
          <g key={r.subject_id}>
            <text
              x={pad.left - 8}
              y={y + 15}
              textAnchor="end"
              fill="#e6edf5"
              fontSize="11"
              fontFamily="monospace"
            >
              {r.subject_id}
            </text>
            <rect x={pad.left} y={y + 4} width={wTask} height="14" fill="#38bdf8" />
            <rect x={pad.left + wTask} y={y + 4} width={wSeed} height="14" fill="#f59e0b" opacity="0.82" />
            <text
              x={pad.left + plotW + 6}
              y={y + 15}
              fill="#9fb0c3"
              fontSize="10"
              fontFamily="monospace"
            >
              ICC {iccFrac.toFixed(2)}
            </text>
          </g>
        );
      })}
      <g transform={`translate(${pad.left}, ${height - 10})`}>
        <rect x="0" y="-8" width="9" height="8" fill="#38bdf8" />
        <text x="13" y="-1" fill="#9fb0c3" fontSize="10">Task Variance Share</text>
        <rect x="145" y="-8" width="9" height="8" fill="#f59e0b" opacity="0.82" />
        <text x="158" y="-1" fill="#9fb0c3" fontSize="10">Seed Noise Share</text>
      </g>
    </svg>
  );
};
