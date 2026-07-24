import React from "react";
import type {
  CampaignBundlePayload,
  StabilityMatrixReport,
  VarianceDecompositionReport,
  VerdictWithExecution,
} from "../types/observatory";
import { VarianceIccChart } from "../charts/VarianceIccChart";
import { StabilityBreakdownChart } from "../charts/StabilityBreakdownChart";
import { RubricCalibrationPanel } from "../components/RubricCalibrationPanel";
import { triggerCsvDownload, verdictsToCsv } from "../utils/csvExport";

interface Props {
  bundle: CampaignBundlePayload | null;
  stability: StabilityMatrixReport | null;
  variance: VarianceDecompositionReport[];
  verdicts: VerdictWithExecution[];
  onRefresh: () => void;
  busy: boolean;
}

export const TelemetrySummaryView: React.FC<Props> = ({
  bundle,
  stability,
  variance,
  verdicts,
  onRefresh,
  busy,
}) => {
  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 16 }}>
      <div className="panel">
        <div className="panel-head">
          <div>
            <h2 className="panel-title">Stability Taxonomy & ANOVA Variance Decomposition</h2>
            <div className="kpi-sub">
              Between-task difficulty variance vs within-seed stochastic noise across subjects and domains
            </div>
          </div>
          <div style={{ display: "flex", gap: 8 }}>
            <button
              className="btn"
              disabled={verdicts.length === 0}
              onClick={() => {
                const name = bundle?.summary.campaign_id ?? "campaign";
                triggerCsvDownload(`${name}-verdicts.csv`, verdictsToCsv(verdicts));
              }}
            >
              Export Verdicts CSV
            </button>
            <button className="btn primary" disabled={busy} onClick={onRefresh}>
              Recompute Telemetry
            </button>
          </div>
        </div>
      </div>

      <div className="grid-2">
        <div className="panel">
          <VarianceIccChart reports={variance} />
        </div>
        <div className="panel">
          <StabilityBreakdownChart summaries={stability?.subject_summaries ?? []} />
        </div>
      </div>

      <RubricCalibrationPanel calibration={bundle?.summary.human_calibration ?? null} />

      <div className="panel">
        <div className="panel-head">
          <h3 className="panel-title">Subject Random-Effects ANOVA Table</h3>
        </div>
        {variance.length === 0 ? (
          <div className="kpi-sub">Run or select a multi-seed campaign to inspect variance components.</div>
        ) : (
          <table className="data-table">
            <thead>
              <tr>
                <th>Subject</th>
                <th>Task Clusters</th>
                <th>Observations</th>
                <th>Mean Pass</th>
                <th>Task Var</th>
                <th>Seed Var</th>
                <th>ICC</th>
                <th>Flaky Tasks</th>
              </tr>
            </thead>
            <tbody>
              {variance.map((r) => (
                <tr key={r.subject_id}>
                  <td className="mono">{r.subject_id}</td>
                  <td className="mono">{r.task_clusters}</td>
                  <td className="mono">{r.total_observations}</td>
                  <td className="mono">{(r.grand_mean * 100).toFixed(2)}%</td>
                  <td className="mono">{r.between_task_variance.toFixed(4)}</td>
                  <td className="mono">{r.within_task_seed_variance.toFixed(4)}</td>
                  <td className="mono">{r.intraclass_correlation_icc.toFixed(3)}</td>
                  <td className="mono">{r.flaky_task_count}</td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </div>

      <div className="panel">
        <div className="panel-head">
          <h3 className="panel-title">
            Notable Seed-Flaky & False-Completion Trap Cells ({stability?.notable_cells.length ?? 0})
          </h3>
        </div>
        {!stability || stability.notable_cells.length === 0 ? (
          <div className="kpi-sub">No flaky or trap cells detected in the sampled set.</div>
        ) : (
          <table className="data-table">
            <thead>
              <tr>
                <th>Subject</th>
                <th>Task ID</th>
                <th>Domain</th>
                <th>Classification</th>
                <th>Passed / Seeds</th>
                <th>False Completions</th>
              </tr>
            </thead>
            <tbody>
              {stability.notable_cells.slice(0, 60).map((c) => (
                <tr key={`${c.subject_id}-${c.task_id}`}>
                  <td className="mono">{c.subject_id}</td>
                  <td className="mono">{c.task_id}</td>
                  <td className="mono">{c.domain}</td>
                  <td>
                    <span
                      className={`pill ${
                        c.stability === "false_completion_trap" ? "fail" : "warn"
                      }`}
                    >
                      {c.stability}
                    </span>
                  </td>
                  <td className="mono">
                    {c.seeds_passed} / {c.seeds_evaluated}
                  </td>
                  <td className="mono">{c.false_completion_seeds}</td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </div>
    </div>
  );
};
