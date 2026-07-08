import React from "react";
import type { SubjectSummary } from "../types/observatory";

interface Props {
  subjects: SubjectSummary[];
}

export const MutationMatrixChart: React.FC<Props> = ({ subjects }) => {
  const width = 560;
  const rowH = 34;
  const pad = { top: 24, right: 24, bottom: 28, left: 175 };
  const height = pad.top + pad.bottom + Math.max(1, subjects.length) * rowH;
  const plotW = width - pad.left - pad.right;

  if (subjects.length === 0) {
    return <div className="kpi-sub">No subject integrity data loaded.</div>;
  }

  return (
    <svg viewBox={`0 0 ${width} ${height}`} style={{ width: "100%", height: "auto" }}>
      <text x={pad.left} y={14} fill="#9fb0c3" fontSize="11" fontFamily="monospace">
        Pass / False-Completion / Residual Failure Mix (%)
      </text>
      {subjects.map((s, idx) => {
        const y = pad.top + idx * rowH;
        const total = Math.max(1, s.total_executions);
        const passFrac = s.passed_executions / total;
        const fcFrac = s.false_completion_count / total;
        const failFrac = Math.max(0, 1 - passFrac - fcFrac);

        const wPass = passFrac * plotW;
        const wFc = fcFrac * plotW;
        const wFail = failFrac * plotW;

        return (
          <g key={s.subject_id}>
            <text
              x={pad.left - 8}
              y={y + 15}
              textAnchor="end"
              fill="#e6edf5"
              fontSize="11"
              fontFamily="monospace"
            >
              {s.subject_id}
            </text>
            <rect x={pad.left} y={y + 4} width={wPass} height="14" fill="#22c55e" />
            <rect x={pad.left + wPass} y={y + 4} width={wFc} height="14" fill="#f59e0b" />
            <rect x={pad.left + wPass + wFc} y={y + 4} width={wFail} height="14" fill="#ef4444" opacity="0.72" />
            <text
              x={pad.left + plotW + 4}
              y={y + 15}
              fill="#9fb0c3"
              fontSize="10"
              fontFamily="monospace"
            >
              {(passFrac * 100).toFixed(0)}%
            </text>
          </g>
        );
      })}
      <g transform={`translate(${pad.left}, ${height - 10})`}>
        <rect x="0" y="-8" width="9" height="8" fill="#22c55e" />
        <text x="13" y="-1" fill="#9fb0c3" fontSize="10">Verified Pass</text>
        <rect x="105" y="-8" width="9" height="8" fill="#f59e0b" />
        <text x="118" y="-1" fill="#9fb0c3" fontSize="10">False Completion</text>
        <rect x="230" y="-8" width="9" height="8" fill="#ef4444" opacity="0.72" />
        <text x="243" y="-1" fill="#9fb0c3" fontSize="10">Verified Fail/Refused</text>
      </g>
    </svg>
  );
};
