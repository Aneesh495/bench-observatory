import React from "react";
import type { PairedComparison } from "../types/observatory";

interface Props {
  comparisons: PairedComparison[];
}

export const PairedForestPlot: React.FC<Props> = ({ comparisons }) => {
  const width = 580;
  const rowH = 38;
  const height = Math.max(140, comparisons.length * rowH + 54);
  const pad = { top: 24, right: 24, bottom: 30, left: 210 };
  const plotW = width - pad.left - pad.right;

  const xPos = (delta: number) => {
    const clamped = Math.max(-1, Math.min(1, delta));
    return pad.left + ((clamped + 1) / 2) * plotW;
  };

  return (
    <svg viewBox={`0 0 ${width} ${height}`} style={{ width: "100%", height: "auto" }}>
      {[-1, -0.5, 0, 0.5, 1].map((tick) => {
        const x = xPos(tick);
        return (
          <g key={tick}>
            <line
              x1={x}
              y1={pad.top}
              x2={x}
              y2={height - pad.bottom}
              stroke={tick === 0 ? "#64748b" : "#253142"}
              strokeDasharray={tick === 0 ? undefined : "3 3"}
            />
            <text x={x} y={height - 10} textAnchor="middle" fill="#8fa3bc" fontSize="10.5" fontFamily="monospace">
              {tick > 0 ? `+${tick.toFixed(1)}` : tick.toFixed(1)}
            </text>
          </g>
        );
      })}
      {comparisons.map((c, idx) => {
        const y = pad.top + idx * rowH + 18;
        const cx = xPos(c.rate_delta_a_minus_b);
        const xLo = xPos(c.bootstrap_delta_ci.lower);
        const xHi = xPos(c.bootstrap_delta_ci.upper);
        const color = c.rate_delta_a_minus_b >= 0 ? "#22c55e" : "#fb7185";
        return (
          <g key={`${c.subject_a}-${c.subject_b}`}>
            <text x={pad.left - 8} y={y + 4} textAnchor="end" fill="#e6edf5" fontSize="11" fontFamily="monospace">
              {c.subject_a.slice(0, 13)} vs {c.subject_b.slice(0, 13)}
            </text>
            <line x1={xLo} y1={y} x2={xHi} y2={y} stroke={color} strokeWidth="2.2" />
            <circle cx={cx} cy={y} r="4.5" fill={color} />
          </g>
        );
      })}
    </svg>
  );
};
