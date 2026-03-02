import React from "react";
import type { SubjectSummary } from "../types/observatory";

const PALETTE = ["#38bdf8", "#22c55e", "#f59e0b", "#a78bfa", "#fb7185"];

interface Props {
  subjects: SubjectSummary[];
}

export const PassAtKChart: React.FC<Props> = ({ subjects }) => {
  const width = 580;
  const height = 270;
  const pad = { top: 24, right: 24, bottom: 38, left: 48 };
  const plotW = width - pad.left - pad.right;
  const plotH = height - pad.top - pad.bottom;

  const kSet = new Set<number>();
  subjects.forEach((s) => s.pass_at_k.forEach((p) => kSet.add(p.k)));
  const kValues = Array.from(kSet).sort((a, b) => a - b);
  if (kValues.length === 0) {
    return <div className="kpi-sub">No pass@k data available.</div>;
  }

  const xPos = (kIdx: number) => {
    if (kValues.length === 1) return pad.left + plotW / 2;
    return pad.left + (kIdx / (kValues.length - 1)) * plotW;
  };
  const yPos = (val: number) => pad.top + (1 - Math.max(0, Math.min(1, val))) * plotH;

  return (
    <svg viewBox={`0 0 ${width} ${height}`} style={{ width: "100%", height: "auto" }}>
      {[0, 0.25, 0.5, 0.75, 1].map((tick) => {
        const y = yPos(tick);
        return (
          <g key={tick}>
            <line x1={pad.left} y1={y} x2={width - pad.right} y2={y} stroke="#253142" strokeDasharray="3 3" />
            <text x={pad.left - 8} y={y + 4} textAnchor="end" fill="#8fa3bc" fontSize="11" fontFamily="monospace">
              {(tick * 100).toFixed(0)}%
            </text>
          </g>
        );
      })}
      {kValues.map((k, idx) => (
        <text
          key={k}
          x={xPos(idx)}
          y={height - 12}
          textAnchor="middle"
          fill="#8fa3bc"
          fontSize="11"
          fontFamily="monospace"
        >
          pass@{k}
        </text>
      ))}
      {subjects.map((sub, sIdx) => {
        const color = PALETTE[sIdx % PALETTE.length];
        const pts = kValues
          .map((k, kIdx) => {
            const est = sub.pass_at_k.find((p) => p.k === k);
            return est ? { k, x: xPos(kIdx) + (sIdx - 1.5) * 5, est } : null;
          })
          .filter((item): item is NonNullable<typeof item> => item !== null);
        const pathD = pts
          .map((p, i) => `${i === 0 ? "M" : "L"} ${p.x.toFixed(1)} ${yPos(p.est.estimate).toFixed(1)}`)
          .join(" ");
        return (
          <g key={sub.subject_id}>
            {pts.length > 1 && <path d={pathD} fill="none" stroke={color} strokeWidth="2.2" />}
            {pts.map((p) => {
              const cy = yPos(p.est.estimate);
              const yLo = yPos(p.est.ci.lower);
              const yHi = yPos(p.est.ci.upper);
              return (
                <g key={`${sub.subject_id}-${p.k}`}>
                  <line x1={p.x} y1={yLo} x2={p.x} y2={yHi} stroke={color} strokeWidth="1.5" opacity={0.75} />
                  <line x1={p.x - 4} y1={yLo} x2={p.x + 4} y2={yLo} stroke={color} strokeWidth="1.5" />
                  <line x1={p.x - 4} y1={yHi} x2={p.x + 4} y2={yHi} stroke={color} strokeWidth="1.5" />
                  <circle cx={p.x} cy={cy} r="4" fill={color} />
                </g>
              );
            })}
          </g>
        );
      })}
      <g transform={`translate(${pad.left}, 8)`}>
        {subjects.map((sub, idx) => (
          <g key={sub.subject_id} transform={`translate(${idx * 132}, 0)`}>
            <rect x="0" y="0" width="10" height="10" rx="2" fill={PALETTE[idx % PALETTE.length]} />
            <text x="14" y="9" fill="#e6edf5" fontSize="10.5" fontFamily="monospace">
              {sub.subject_id.slice(0, 16)}
            </text>
          </g>
        ))}
      </g>
    </svg>
  );
};
