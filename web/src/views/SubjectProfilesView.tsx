import React from "react";
import type {
  ReproducibilityManifest,
  SubjectCapabilityProfile,
} from "../types/observatory";
import { SubjectRadarCompareChart } from "../charts/SubjectRadarCompareChart";
import { SubjectErrorMixChart } from "../charts/SubjectErrorMixChart";
import { ProvenanceProofDrawer } from "../components/ProvenanceProofDrawer";
import { ErrorTaxonomyCard } from "../components/ErrorTaxonomyCard";

interface Props {
  profiles: SubjectCapabilityProfile[];
  manifest: ReproducibilityManifest | null;
  onRefresh: () => void;
  busy: boolean;
}

export const SubjectProfilesView: React.FC<Props> = ({
  profiles,
  manifest,
  onRefresh,
  busy,
}) => {
  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 16 }}>
      <div className="panel">
        <div className="panel-head">
          <div>
            <h2 className="panel-title">Subject Latency Quantiles, Refusal F1 & Error Profiles</h2>
            <div className="kpi-sub">
              Per-subject p50/p90/p95/p99 latency distributions, refusal calibration precision/recall, and domain extremes
            </div>
          </div>
          <button className="btn primary" disabled={busy} onClick={onRefresh}>
            Refresh Capability Profiles
          </button>
        </div>
        <div className="grid-2" style={{ marginTop: 12 }}>
          <SubjectRadarCompareChart profiles={profiles} />
          <SubjectErrorMixChart profiles={profiles} />
        </div>
      </div>

      <ErrorTaxonomyCard profiles={profiles} />

      <div className="panel">
        <div className="panel-head">
          <h3 className="panel-title">Quantitative Capability & Latency Breakdown</h3>
        </div>
        {profiles.length === 0 ? (
          <div className="kpi-sub">Select or run a campaign to compute subject capability profiles.</div>
        ) : (
          <table className="data-table">
            <thead>
              <tr>
                <th>Subject</th>
                <th>Verdicts</th>
                <th>p50 / p90 / p95 / p99 (ms)</th>
                <th>Max ms</th>
                <th>Refusal P / R / F1</th>
                <th>Strongest Domain</th>
                <th>Weakest Domain</th>
                <th>Error Breakdown</th>
              </tr>
            </thead>
            <tbody>
              {profiles.map((p) => {
                const errSummary = Object.entries(p.top_error_categories)
                  .map(([k, v]) => `${k}:${v}`)
                  .join(", ");
                return (
                  <tr key={p.subject_id}>
                    <td className="mono">{p.subject_id}</td>
                    <td className="mono">{p.total_verdicts}</td>
                    <td className="mono">
                      {p.latency.p50_ms} / {p.latency.p90_ms} / {p.latency.p95_ms} / {p.latency.p99_ms}
                    </td>
                    <td className="mono">{p.latency.max_ms}</td>
                    <td className="mono">
                      {(p.refusal.precision * 100).toFixed(0)}% / {(p.refusal.recall * 100).toFixed(0)}% /{" "}
                      {(p.refusal.f1 * 100).toFixed(0)}%
                    </td>
                    <td className="mono">{p.strongest_domain ?? "-"}</td>
                    <td className="mono">{p.weakest_domain ?? "-"}</td>
                    <td className="mono">{errSummary || "none"}</td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        )}
      </div>

      <ProvenanceProofDrawer manifest={manifest} />
    </div>
  );
};
