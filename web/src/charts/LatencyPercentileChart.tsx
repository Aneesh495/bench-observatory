import React from "react";
import type { SubjectSummary } from "../types/observatory";

interface Props {
  subjects: SubjectSummary[];
}

export const LatencyPercentileChart: React.FC<Props> = ({ subjects }) => {
  const width = 560;
  const rowH = 34;
  const pad = { top: 24, right: 24, bottom: 28, left: 175 };
  const height = pad.top + pad.bottom + Math.max(1, subjects.length) * rowH;
  const plotW = width - pad.left - pad.right;

  if (subjects.length === 0) {
    return <div className="kpi-sub">No latency telemetry available.</div>;
  }

  const maxMs = Math.max(10, ...subjects.map((s) => Math.max(s.p95_wall_time_ms, s.mean_wall_time_ms)));

  return (
    <svg viewBox={`0 0 ${width} ${height}`} style={{ width: "100%", height: "auto" }}>
      <text x={pad.left} y={14} fill="#9fb0c3" fontSize="11" fontFamily="monospace">
        Wall-Time Latency (Mean vs P95 ms per execution)
      </text>
      {subjects.map((s, idx) => {
        const y = pad.top + idx * rowH;
        const wMean = Math.max(2, (s.mean_wall_time_ms / maxMs) * plotW);
        const wP95 = Math.max(2, (s.p95_wall_time_ms / maxMs) * plotW);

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
            <rect x={pad.left} y={y + 2} width={wP95} height="8" fill="#6366f1" rx="2" opacity="0.7" />
            <rect x={pad.left} y={y + 12} width={wMean} height="8" fill="#38bdf8" rx="2" />
            <text
              x={pad.left + Math.max(wP95, wMean) + 6}
              y={y + 15}
              fill="#9fb0c3"
              fontSize="10"
              fontFamily="monospace"
            >
              {s.mean_wall_time_ms.toFixed(0)}/{s.p95_wall_time_ms}ms
            </text>
          </g>
        );
      })}
      <g transform={`translate(${pad.left}, ${height - 10})`}>
        <rect x="0" y="-8" width="9" height="8" fill="#38bdf8" />
        <text x="13" y="-1" fill="#9fb0c3" fontSize="10">Mean ms</text>
        <rect x="90" y="-8" width="9" height="8" fill="#6366f1" opacity="0.7" />
        <text x="103" y="-1" fill="#9fb0c3" fontSize="10">P95 ms</text>
      </g>
    </svg>
  );
};
