import React from "react";
import type { SubjectCalibrationSummary } from "../types/observatory";

const PALETTE = ["#38bdf8", "#22c55e", "#f59e0b", "#a78bfa"];

interface Props {
  calibration: SubjectCalibrationSummary[];
}

export const CalibrationCurveChart: React.FC<Props> = ({ calibration }) => {
  const width = 560;
  const height = 260;
  const pad = { top: 24, right: 24, bottom: 38, left: 48 };
  const plotW = width - pad.left - pad.right;
  const plotH = height - pad.top - pad.bottom;

  const xPos = (v: number) => pad.left + Math.max(0, Math.min(1, v)) * plotW;
  const yPos = (v: number) => pad.top + (1 - Math.max(0, Math.min(1, v))) * plotH;

  return (
    <svg viewBox={`0 0 ${width} ${height}`} style={{ width: "100%", height: "auto" }}>
      <line
        x1={xPos(0)}
        y1={yPos(0)}
        x2={xPos(1)}
        y2={yPos(1)}
        stroke="#64748b"
        strokeDasharray="4 4"
      />
      {[0, 0.25, 0.5, 0.75, 1].map((t) => (
        <g key={t}>
          <line x1={pad.left} y1={yPos(t)} x2={width - pad.right} y2={yPos(t)} stroke="#253142" strokeDasharray="3 3" />
          <text x={pad.left - 8} y={yPos(t) + 4} textAnchor="end" fill="#8fa3bc" fontSize="10.5" fontFamily="monospace">
            {t.toFixed(2)}
          </text>
        </g>
      ))}
      {calibration.map((sub, sIdx) => {
        const color = PALETTE[sIdx % PALETTE.length];
        const pts = sub.bins.filter((b) => b.count > 0);
        const pathD = pts
          .map((b, i) => `${i === 0 ? "M" : "L"} ${xPos(b.mean_confidence).toFixed(1)} ${yPos(b.empirical_accuracy).toFixed(1)}`)
          .join(" ");
        return (
          <g key={sub.subject_id}>
            {pts.length > 1 && <path d={pathD} fill="none" stroke={color} strokeWidth="2" />}
            {pts.map((b) => (
              <circle
                key={`${sub.subject_id}-${b.bin_index}`}
                cx={xPos(b.mean_confidence)}
                cy={yPos(b.empirical_accuracy)}
                r="4"
                fill={color}
              />
            ))}
          </g>
        );
      })}
      <text x={width / 2} y={height - 8} textAnchor="middle" fill="#8fa3bc" fontSize="11" fontFamily="monospace">
        Mean Confidence vs Empirical Accuracy (Diagonal = Ideal Calibration)
      </text>
    </svg>
  );
};
