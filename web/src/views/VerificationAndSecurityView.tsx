import React from "react";
import type {
  CampaignBundlePayload,
  SandboxSecurityAudit,
} from "../types/observatory";

interface Props {
  bundle: CampaignBundlePayload | null;
  probes: SandboxSecurityAudit | null;
  onVerify: () => void;
  onNegControls: () => void;
  onRunProbes: () => void;
  busy: boolean;
}

export const VerificationAndSecurityView: React.FC<Props> = ({
  bundle,
  probes,
  onVerify,
  onNegControls,
  onRunProbes,
  busy,
}) => {
  const ver = bundle?.verification ?? null;
  const neg = bundle?.negative_controls ?? null;

  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 16 }}>
      <div className="panel">
        <div className="panel-head">
          <h2 className="panel-title">Independent Evidence Bundle Verification</h2>
          <div style={{ display: "flex", gap: 8 }}>
            <button className="btn primary" disabled={busy || !bundle} onClick={onVerify}>
              Run Independent Verifier
            </button>
            <button className="btn" disabled={busy || !bundle} onClick={onNegControls}>
              Run 6 Semantic Negative Controls
            </button>
          </div>
        </div>
        {!ver ? (
          <div className="kpi-sub">Run verification on the active bundle to inspect all 8 integrity invariants.</div>
        ) : (
          <table className="data-table">
            <thead>
              <tr>
                <th>Check Name</th>
                <th>Status</th>
                <th>Category</th>
                <th>Detail</th>
              </tr>
            </thead>
            <tbody>
              {ver.checks.map((c) => (
                <tr key={c.check_name}>
                  <td className="mono">{c.check_name}</td>
                  <td>
                    <span className={`pill ${c.passed ? "ok" : "fail"}`}>
                      {c.passed ? "PASS" : "FAIL"}
                    </span>
                  </td>
                  <td className="mono">{c.error_category}</td>
                  <td className="mono">{c.detail}</td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </div>

      <div className="panel">
        <div className="panel-head">
          <h2 className="panel-title">Semantic Negative Controls (Tamper + Recomputed Hashes)</h2>
          <div className="kpi-sub">
            {neg
              ? `Rejected ${neg.rejected_count}/${neg.total_controls} mutated bundles`
              : "Every negative control recomputes ordinary file SHA-256 digests to test deep semantic checks."}
          </div>
        </div>
        {neg && (
          <table className="data-table">
            <thead>
              <tr>
                <th>Control ID</th>
                <th>Mutation Applied</th>
                <th>Ordinary Hashes Recomputed</th>
                <th>Verifier Decision</th>
                <th>Detected By</th>
              </tr>
            </thead>
            <tbody>
              {neg.cases.map((c) => (
                <tr key={c.control_id}>
                  <td className="mono">{c.control_id}</td>
                  <td className="mono">{c.mutation_applied}</td>
                  <td className="mono">{String(c.ordinary_hashes_recomputed)}</td>
                  <td>
                    <span className={`pill ${c.rejected_by_verifier ? "ok" : "fail"}`}>
                      {c.rejected_by_verifier ? "REJECTED" : "MISSED"}
                    </span>
                  </td>
                  <td className="mono">{c.detected_checks.join(" | ")}</td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </div>

      <div className="panel">
        <div className="panel-head">
          <h2 className="panel-title">Inert Sandbox Budget & Isolation Probes</h2>
          <button className="btn" disabled={busy} onClick={onRunProbes}>
            Execute Sandbox Probes
          </button>
        </div>
        {probes && (
          <table className="data-table">
            <thead>
              <tr>
                <th>Probe ID</th>
                <th>Result</th>
                <th>Observed Category</th>
                <th>Detail</th>
              </tr>
            </thead>
            <tbody>
              {probes.checks.map((p) => (
                <tr key={p.probe_id}>
                  <td className="mono">{p.probe_id}</td>
                  <td>
                    <span className={`pill ${p.passed ? "ok" : "fail"}`}>
                      {p.passed ? "PASS" : "FAIL"}
                    </span>
                  </td>
                  <td className="mono">{p.observed_category}</td>
                  <td className="mono">{p.detail}</td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </div>
    </div>
  );
};
