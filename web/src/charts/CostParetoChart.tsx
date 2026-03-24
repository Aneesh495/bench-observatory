import React from "react";
import type { ParetoPoint } from "../types/observatory";

interface Props {
  points: ParetoPoint[];
}

export const CostParetoChart: React.FC<Props> = ({ points }) => {
  const width = 560;
  const height = 260;
  const pad = { top: 24, right: 24, bottom: 38, left: 54 };
  const plotW = width - pad.left - pad.right;
  const plotH = height - pad.top - pad.bottom;

  if (points.length === 0) {
    return <div className="kpi-sub">No Pareto points available.</div>;
  }

  const maxCost = Math.max(0.001, ...points.map((p) => p.total_cost_usd)) * 1.12;
  const xPos = (cost: number) => pad.left + (cost / maxCost) * plotW;
  const yPos = (pass1: number) => pad.top + (1 - Math.max(0, Math.min(1, pass1))) * plotH;

  const frontier = [...points]
    .filter((p) => p.cost_pareto_optimal)
    .sort((a, b) => a.total_cost_usd - b.total_cost_usd);
  const frontierPath = frontier
    .map((p, idx) => `${idx === 0 ? "M" : "L"} ${xPos(p.total_cost_usd).toFixed(1)} ${yPos(p.pass_at_1).toFixed(1)}`)
    .join(" ");

  return (
    <svg viewBox={`0 0 ${width} ${height}`} style={{ width: "100%", height: "auto" }}>
      {[0, 0.25, 0.5, 0.75, 1].map((tick) => {
        const y = yPos(tick);
        return (
          <g key={tick}>
            <line x1={pad.left} y1={y} x2={width - pad.right} y2={y} stroke="#253142" strokeDasharray="3 3" />
            <text x={pad.left - 8} y={y + 4} textAnchor="end" fill="#8fa3bc" fontSize="10.5" fontFamily="monospace">
              {(tick * 100).toFixed(0)}%
            </text>
          </g>
        );
      })}
      {frontier.length > 1 && (
        <path d={frontierPath} fill="none" stroke="#22c55e" strokeWidth="2" strokeDasharray="4 3" />
      )}
      {points.map((p) => {
        const cx = xPos(p.total_cost_usd);
        const cy = yPos(p.pass_at_1);
        const color = p.cost_pareto_optimal ? "#22c55e" : "#38bdf8";
        return (
          <g key={p.subject_id}>
            <circle cx={cx} cy={cy} r={p.cost_pareto_optimal ? 6 : 4.5} fill={color} />
            <text x={cx + 8} y={cy + 3} fill="#e6edf5" fontSize="10.5" fontFamily="monospace">
              {p.subject_id}
            </text>
          </g>
        );
      })}
      <text x={width / 2} y={height - 8} textAnchor="middle" fill="#8fa3bc" fontSize="11" fontFamily="monospace">
        Total Campaign Cost (USD, max ${maxCost.toFixed(4)})
      </text>
    </svg>
  );
};
