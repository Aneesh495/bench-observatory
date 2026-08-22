import React from "react";
import type { AdjustedPairedTest } from "../types/observatory";

interface Props {
  tests: AdjustedPairedTest[];
}

export const RankSeparationSummary: React.FC<Props> = ({ tests }) => {
  if (tests.length === 0) return null;
  const sigCount = tests.filter((t) => t.significant_at_05).length;

  return (
    <div className="panel" style={{ marginBottom: 12 }}>
      <div className="panel-head">
        <div>
          <h3 className="panel-title">Leaderboard Separation Verdict</h3>
          <div className="kpi-sub">
            {sigCount} of {tests.length} subject pairs show statistically significant difference after Benjamini-Hochberg FDR (alpha=0.05)
          </div>
        </div>
        <span className={`pill ${sigCount > 0 ? "ok" : "warn"}`}>
          {sigCount}/{tests.length} DISTINCT PAIRS
        </span>
      </div>
    </div>
  );
};
