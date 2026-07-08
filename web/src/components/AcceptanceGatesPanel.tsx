import React from "react";
import type { AcceptanceGateReport } from "../types/observatory";
import { gatesToCsv, triggerCsvDownload } from "../utils/csvExport";

interface Props {
  gates: AcceptanceGateReport | null;
  onRefresh: () => void;
  busy: boolean;
}

export const AcceptanceGatesPanel: React.FC<Props> = ({
  gates,
  onRefresh,
  busy,
}) => {
  return (
    <div className="panel">
      <div className="panel-head">
        <div>
          <h2 className="panel-title">Acceptance Gate Scorecard (G01 - G06)</h2>
          <div className="kpi-sub">
            {gates
              ? `${gates.gates_passed}/${gates.gates_total} gates satisfied`
              : "Evaluate acceptance gates against the active evidence bundle"}
          </div>
        </div>
        <div style={{ display: "flex", gap: 8 }}>
          <button
            className="btn"
            disabled={!gates}
            onClick={() => {
              if (!gates) return;
              triggerCsvDownload(`${gates.campaign_id}-gates.csv`, gatesToCsv(gates));
            }}
          >
            Export CSV
          </button>
          <button className="btn" disabled={busy} onClick={onRefresh}>
            Evaluate Gates
          </button>
        </div>
      </div>
      {gates && (
        <table className="data-table">
          <thead>
            <tr>
              <th>Gate</th>
              <th>Title</th>
              <th>Status</th>
              <th>Observed Metric</th>
              <th>Threshold</th>
            </tr>
          </thead>
          <tbody>
            {gates.gates.map((g) => (
              <tr key={g.gate_id}>
                <td className="mono">{g.gate_id}</td>
                <td>{g.title}</td>
                <td>
                  <span className={`pill ${g.passed ? "ok" : "fail"}`}>
                    {g.passed ? "PASS" : "OPEN"}
                  </span>
                </td>
                <td className="mono">{g.observed_metric}</td>
                <td className="mono">{g.threshold_requirement}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </div>
  );
};
