import React, { useState } from "react";

interface Props {
  open: boolean;
  busy: boolean;
  onClose: () => void;
  onLaunch: (split: "dev" | "held_out", campaignId: string) => void;
}

export const LiveCampaignModal: React.FC<Props> = ({
  open,
  busy,
  onClose,
  onLaunch,
}) => {
  const [split, setSplit] = useState<"dev" | "held_out">("dev");
  const [campaignId, setCampaignId] = useState<string>("interactive-dev-run");

  if (!open) return null;

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal-panel" onClick={(e) => e.stopPropagation()} style={{ maxWidth: 480 }}>
        <div className="panel-head">
          <h3 className="panel-title">Configure & Launch Offline Campaign</h3>
          <button className="btn" onClick={onClose}>Close</button>
        </div>
        <div style={{ display: "flex", flexDirection: "column", gap: 12, marginTop: 10 }}>
          <label style={{ display: "flex", flexDirection: "column", gap: 4 }}>
            <span className="kpi-sub">Suite Split</span>
            <select
              className="select"
              value={split}
              onChange={(e) => {
                const v = e.target.value as "dev" | "held_out";
                setSplit(v);
                setCampaignId(v === "dev" ? "interactive-dev-run" : "interactive-held-out");
              }}
            >
              <option value="dev">dev (24 uncontaminated rapid smoke tasks)</option>
              <option value="held_out">held_out (sealed evaluation cohort across 4 subjects x 3 seeds)</option>
            </select>
          </label>

          <label style={{ display: "flex", flexDirection: "column", gap: 4 }}>
            <span className="kpi-sub">Campaign Identifier</span>
            <input
              className="input"
              value={campaignId}
              onChange={(e) => setCampaignId(e.target.value)}
              placeholder="e.g. regression-check-01"
            />
          </label>

          <div className="kpi-sub">
            Executes 4 authorized offline subjects (`local-synth-beam`, `local-retrieval-pro`, `local-synth-fast`, `deterministic-baseline`) inside isolated sandboxes with signed sampling receipts and hidden re-grading.
          </div>

          <div style={{ display: "flex", justifyContent: "flex-end", gap: 8, marginTop: 6 }}>
            <button className="btn" onClick={onClose}>Cancel</button>
            <button
              className="btn primary"
              disabled={busy || campaignId.trim().length < 2}
              onClick={() => {
                onLaunch(split, campaignId.trim());
                onClose();
              }}
            >
              Execute Sealed Run
            </button>
          </div>
        </div>
      </div>
    </div>
  );
};
