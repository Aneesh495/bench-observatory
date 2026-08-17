import React from "react";
import type { SuiteOverview } from "../types/observatory";

interface Props {
  suite: SuiteOverview | null;
}

export const SplitPolicyBanner: React.FC<Props> = ({ suite }) => {
  if (!suite) return null;
  const manifest = suite.sealed_manifest;
  const heldCount = suite.tasks.filter((t) => t.split === "held_out").length;
  const devCount = suite.tasks.filter((t) => t.split === "dev").length;

  return (
    <div className="panel" style={{ marginBottom: 14 }}>
      <div className="panel-head">
        <div>
          <h3 className="panel-title">Split Freeze & Rights-Cleared Corpus Verification</h3>
          <div className="kpi-sub">
            Suite `{suite.suite_id}` | held_out={heldCount} | dev={devCount} | merkle=
            {manifest ? `${manifest.merkle_root.slice(0, 16)}...` : "unsealed"}
          </div>
        </div>
        <span className={`pill ${manifest ? "ok" : "warn"}`}>
          {manifest ? "MERKLE FROZEN" : "MUTABLE"}
        </span>
      </div>
    </div>
  );
};
