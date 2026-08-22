import React from "react";
import type {
  AcceptanceGateReport,
  AdjustedPairedTest,
  AuditChainResponse,
  SubjectSimilarityPair,
} from "../types/observatory";
import { AcceptanceGatesPanel } from "../components/AcceptanceGatesPanel";
import { RankSeparationSummary } from "../components/RankSeparationSummary";
import { PowerCurveChart } from "../charts/PowerCurveChart";

interface Props {
  powerTests: AdjustedPairedTest[];
  auditChain: AuditChainResponse | null;
  similarity: SubjectSimilarityPair[];
  gates: AcceptanceGateReport | null;
  onRefresh: () => void;
  busy: boolean;
}

export const AuditAndPowerView: React.FC<Props> = ({
  powerTests,
  auditChain,
  similarity,
  gates,
  onRefresh,
  busy,
}) => {
  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 16 }}>
      <AcceptanceGatesPanel gates={gates} onRefresh={onRefresh} busy={busy} />

      <div className="panel">
        <div className="panel-head">
          <div>
            <h2 className="panel-title">Multiple-Comparison FDR & Statistical Power (MDE at 80%)</h2>
            <div className="kpi-sub">
              Benjamini-Hochberg adjusted McNemar p-values and minimum detectable effect sizes
            </div>
          </div>
          <button className="btn primary" disabled={busy} onClick={onRefresh}>
            Refresh Audit & Power
          </button>
        </div>
        {powerTests.length === 0 ? (
          <div className="kpi-sub">Load a multi-subject campaign to compute BH-FDR adjusted tests.</div>
        ) : (
          <div style={{ display: "flex", flexDirection: "column", gap: 14 }}>
            <RankSeparationSummary tests={powerTests} />
            <PowerCurveChart tests={powerTests} />
            <table className="data-table">
            <thead>
              <tr>
                <th>Pair</th>
                <th>Paired N</th>
                <th>Raw p</th>
                <th>BH Adjusted p</th>
                <th>Significant (alpha=0.05)</th>
                <th>MDE (80% Power)</th>
                <th>Achieved Power</th>
              </tr>
            </thead>
            <tbody>
              {powerTests.map((t) => (
                <tr key={`${t.subject_a}-${t.subject_b}`}>
                  <td className="mono">{t.subject_a} vs {t.subject_b}</td>
                  <td className="mono">{t.paired_n}</td>
                  <td className="mono">{t.raw_p_value.toFixed(5)}</td>
                  <td className="mono">{t.bh_adjusted_p_value.toFixed(5)}</td>
                  <td>
                    <span className={`pill ${t.significant_at_05 ? "ok" : "warn"}`}>
                      {t.significant_at_05 ? "SIGNIFICANT" : "null"}
                    </span>
                  </td>
                  <td className="mono">{(t.mde_80_power * 100).toFixed(2)}%</td>
                  <td className="mono">{(t.achieved_power_est * 100).toFixed(1)}%</td>
                </tr>
              ))}
            </tbody>
          </table>
          </div>
        )}
      </div>

      <div className="grid-2">
        <div className="panel">
          <div className="panel-head">
            <h3 className="panel-title">Cross-Subject Solution Similarity</h3>
          </div>
          {similarity.length === 0 ? (
            <div className="kpi-sub">No paired solution similarity metrics loaded.</div>
          ) : (
            <table className="data-table">
              <thead>
                <tr>
                  <th>Subject Pair</th>
                  <th>Tasks</th>
                  <th>Alpha-AST Jaccard</th>
                  <th>Exact Overlap</th>
                </tr>
              </thead>
              <tbody>
                {similarity.map((s) => (
                  <tr key={`${s.subject_a}-${s.subject_b}`}>
                    <td className="mono">{s.subject_a} vs {s.subject_b}</td>
                    <td className="mono">{s.tasks_compared}</td>
                    <td className="mono">{s.mean_alpha_jaccard.toFixed(3)}</td>
                    <td className="mono">{(s.exact_match_fraction * 100).toFixed(1)}%</td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </div>

        <div className="panel">
          <div className="panel-head">
            <h3 className="panel-title">Hash-Chained Campaign Audit Trail</h3>
            {auditChain && (
              <span className={`pill ${auditChain.chain_valid ? "ok" : "fail"}`}>
                {auditChain.chain_valid ? `VALID (${auditChain.entry_count})` : "BROKEN"}
              </span>
            )}
          </div>
          {!auditChain || auditChain.entries.length === 0 ? (
            <div className="kpi-sub">No audit chain events recorded for this bundle.</div>
          ) : (
            <table className="data-table">
              <thead>
                <tr>
                  <th>Seq</th>
                  <th>Event</th>
                  <th>Actor</th>
                  <th>Entry Hash</th>
                </tr>
              </thead>
              <tbody>
                {auditChain.entries.map((e) => (
                  <tr key={e.sequence}>
                    <td className="mono">#{e.sequence}</td>
                    <td className="mono">{e.event_type}</td>
                    <td className="mono">{e.actor}</td>
                    <td className="mono">{e.entry_hash.slice(0, 14)}...</td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </div>
      </div>
    </div>
  );
};
