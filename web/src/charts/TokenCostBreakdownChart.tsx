import React from "react";
import type { SubjectSummary } from "../types/observatory";

interface Props {
  subjects: SubjectSummary[];
}

export const TokenCostBreakdownChart: React.FC<Props> = ({ subjects }) => {
  const width = 560;
  const height = 220;
  const pad = { top: 20, right: 24, bottom: 30, left: 140 };
  const plotW = width - pad.left - pad.right;

  if (subjects.length === 0) {
    return <div className="kpi-sub">No token telemetry available.</div>;
  }

  const maxTokens = Math.max(
    1,
    ...subjects.map((s) => s.total_prompt_tokens + s.total_completion_tokens)
  );

  return (
    <svg viewBox={`0 0 ${width} ${height}`} style={{ width: "100%", height: "auto" }}>
      {subjects.map((s, idx) => {
        const y = pad.top + idx * 40;
        const wPrompt = (s.total_prompt_tokens / maxTokens) * plotW;
        const wComp = (s.total_completion_tokens / maxTokens) * plotW;
        return (
          <g key={s.subject_id}>
            <text x={pad.left - 8} y={y + 16} textAnchor="end" fill="#e6edf5" fontSize="11" fontFamily="monospace">
              {s.subject_id.slice(0, 18)}
            </text>
            <rect x={pad.left} y={y + 3} width={wPrompt} height="18" fill="#0284c7" rx="2" />
            <rect x={pad.left + wPrompt} y={y + 3} width={wComp} height="18" fill="#22c55e" rx="2" />
            <text x={pad.left + wPrompt + wComp + 6} y={y + 16} fill="#8fa3bc" fontSize="10.5" fontFamily="monospace">
              {(s.total_prompt_tokens + s.total_completion_tokens).toLocaleString()}
            </text>
          </g>
        );
      })}
      <g transform={`translate(${pad.left}, ${height - 16})`}>
        <rect x="0" y="-8" width="10" height="10" fill="#0284c7" />
        <text x="14" y="1" fill="#8fa3bc" fontSize="10.5" fontFamily="monospace">Prompt Tokens</text>
        <rect x="120" y="-8" width="10" height="10" fill="#22c55e" />
        <text x="134" y="1" fill="#8fa3bc" fontSize="10.5" fontFamily="monospace">Completion Tokens</text>
      </g>
    </svg>
  );
};
