import React from "react";
import type { TaskItemParameters } from "../types/observatory";

interface Props {
  items: TaskItemParameters[];
}

export const IrtScatterChart: React.FC<Props> = ({ items }) => {
  const width = 560;
  const height = 250;
  const pad = { top: 20, right: 24, bottom: 38, left: 48 };
  const plotW = width - pad.left - pad.right;
  const plotH = height - pad.top - pad.bottom;

  if (items.length === 0) {
    return <div className="kpi-sub">No IRT item parameters computed.</div>;
  }

  const xPos = (b: number) => pad.left + ((Math.max(-4, Math.min(4, b)) + 4) / 8) * plotW;
  const yPos = (a: number) => pad.top + (1 - Math.max(0, Math.min(3, a)) / 3) * plotH;

  return (
    <svg viewBox={`0 0 ${width} ${height}`} style={{ width: "100%", height: "auto" }}>
      {[-3, -1.5, 0, 1.5, 3].map((t) => (
        <line
          key={t}
          x1={xPos(t)}
          y1={pad.top}
          x2={xPos(t)}
          y2={height - pad.bottom}
          stroke={t === 0 ? "#475569" : "#253142"}
          strokeDasharray="3 3"
        />
      ))}
      {[0.5, 1, 1.5, 2, 2.5].map((a) => (
        <line
          key={a}
          x1={pad.left}
          y1={yPos(a)}
          x2={width - pad.right}
          y2={yPos(a)}
          stroke="#253142"
          strokeDasharray="3 3"
        />
      ))}
      {items.map((it) => (
        <circle
          key={it.task_id}
          cx={xPos(it.difficulty_b)}
          cy={yPos(it.discrimination_a)}
          r={it.degenerate_item ? 3.2 : 3.8}
          fill={it.degenerate_item ? "#f59e0b" : "#38bdf8"}
          opacity={0.75}
        >
          <title>
            {`${it.task_id}: b=${it.difficulty_b.toFixed(2)}, a=${it.discrimination_a.toFixed(2)}, pass=${(it.mean_pass_rate * 100).toFixed(0)}%`}
          </title>
        </circle>
      ))}
      <text x={width / 2} y={height - 8} textAnchor="middle" fill="#8fa3bc" fontSize="11" fontFamily="monospace">
        IRT Item Difficulty (b: -4 easy to +4 hard) vs Discrimination (a)
      </text>
    </svg>
  );
};
