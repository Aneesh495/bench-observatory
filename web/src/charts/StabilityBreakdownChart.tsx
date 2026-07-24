import React from "react";
import type { SubjectStabilitySummary } from "../types/observatory";

interface Props {
  summaries: SubjectStabilitySummary[];
}

export const StabilityBreakdownChart: React.FC<Props> = ({ summaries }) => {
  const width = 560;
  const rowH = 34;
  const pad = { top: 24, right: 64, bottom: 28, left: 175 };
  const height = pad.top + pad.bottom + Math.max(1, summaries.length) * rowH;
  const plotW = width - pad.left - pad.right;

  if (summaries.length === 0) {
    return <div className="kpi-sub">No multi-seed task stability records available.</div>;
  }

  return (
    <svg viewBox={`0 0 ${width} ${height}`} style={{ width: "100%", height: "auto" }}>
      <text x={pad.left} y={14} fill="#9fb0c3" fontSize="11" fontFamily="monospace">
        Per-Task Stability Across Seeds (Pass / Flaky / False-Comp / Fail)
      </text>
      {summaries.map((s, idx) => {
        const y = pad.top + idx * rowH;
        const n = Math.max(1, s.total_tasks);
        const wPass = (s.always_pass / n) * plotW;
        const wFlaky = (s.seed_flaky / n) * plotW;
        const wFc = (s.false_completion_trap / n) * plotW;
        const wFail = (s.always_fail / n) * plotW;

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
            <rect x={pad.left + wPass} y={y + 4} width={wFlaky} height="14" fill="#38bdf8" />
            <rect x={pad.left + wPass + wFlaky} y={y + 4} width={wFc} height="14" fill="#f59e0b" />
            <rect
              x={pad.left + wPass + wFlaky + wFc}
              y={y + 4}
              width={wFail}
              height="14"
              fill="#ef4444"
              opacity="0.72"
            />
            <text
              x={pad.left + plotW + 6}
              y={y + 15}
              fill="#9fb0c3"
              fontSize="10"
              fontFamily="monospace"
            >
              {(s.flakiness_rate * 100).toFixed(1)}% flk
            </text>
          </g>
        );
      })}
      <g transform={`translate(${pad.left}, ${height - 10})`}>
        <rect x="0" y="-8" width="9" height="8" fill="#22c55e" />
        <text x="13" y="-1" fill="#9fb0c3" fontSize="10">AlwaysPass</text>
        <rect x="92" y="-8" width="9" height="8" fill="#38bdf8" />
        <text x="105" y="-1" fill="#9fb0c3" fontSize="10">SeedFlaky</text>
        <rect x="176" y="-8" width="9" height="8" fill="#f59e0b" />
        <text x="189" y="-1" fill="#9fb0c3" fontSize="10">FalseComp</text>
        <rect x="262" y="-8" width="9" height="8" fill="#ef4444" opacity="0.72" />
        <text x="275" y="-1" fill="#9fb0c3" fontSize="10">AlwaysFail</text>
      </g>
    </svg>
  );
};
