import React from "react";
import type { AdjustedPairedTest } from "../types/observatory";

interface Props {
  tests: AdjustedPairedTest[];
}

export const PowerCurveChart: React.FC<Props> = ({ tests }) => {
  const width = 560;
  const height = 220;
  const pad = { top: 20, right: 24, bottom: 36, left: 190 };
  const plotW = width - pad.left - pad.right;

  if (tests.length === 0) {
    return <div className="kpi-sub">No paired power estimates available.</div>;
  }

  return (
    <svg viewBox={`0 0 ${width} ${height}`} style={{ width: "100%", height: "auto" }}>
      {tests.slice(0, 6).map((t, idx) => {
        const y = pad.top + idx * 28;
        const wPower = Math.max(2, t.achieved_power_est * plotW);
        const wMde = Math.max(2, t.mde_80_power * plotW);
        return (
          <g key={`${t.subject_a}-${t.subject_b}`}>
            <text x={pad.left - 8} y={y + 14} textAnchor="end" fill="#e6edf5" fontSize="10.5" fontFamily="monospace">
              {t.subject_a.slice(0, 12)} vs {t.subject_b.slice(0, 12)}
            </text>
            <rect x={pad.left} y={y + 3} width={wPower} height="9" fill="#22c55e" rx="2" />
            <rect x={pad.left} y={y + 14} width={wMde} height="6" fill="#38bdf8" rx="2" />
          </g>
        );
      })}
      <g transform={`translate(${pad.left}, ${height - 14})`}>
        <rect x="0" y="-8" width="10" height="8" fill="#22c55e" />
        <text x="14" y="0" fill="#8fa3bc" fontSize="10" fontFamily="monospace">Achieved Power</text>
        <rect x="130" y="-8" width="10" height="8" fill="#38bdf8" />
        <text x="144" y="0" fill="#8fa3bc" fontSize="10" fontFamily="monospace">80%-Power MDE</text>
      </g>
    </svg>
  );
};
