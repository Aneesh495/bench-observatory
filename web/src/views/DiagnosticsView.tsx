import React from "react";
import type { DiagnosticsBundle } from "../types/observatory";
import { CostParetoChart } from "../charts/CostParetoChart";
import { CalibrationCurveChart } from "../charts/CalibrationCurveChart";
import { IrtScatterChart } from "../charts/IrtScatterChart";
import { DomainHeatmapChart } from "../charts/DomainHeatmapChart";
import type { TaskSubjectMatrix } from "../types/observatory";

interface Props {
  diagnostics: DiagnosticsBundle | null;
  matrix: TaskSubjectMatrix | null;
  onRefresh: () => void;
  busy: boolean;
}

export const DiagnosticsView: React.FC<Props> = ({
  diagnostics,
  matrix,
  onRefresh,
  busy,
}) => {
  if (!diagnostics) {
    return (
      <div className="panel">
        <div className="panel-head">
          <h2 className="panel-title">IRT, Pareto Frontier & Calibration Diagnostics</h2>
          <button className="btn primary" disabled={busy} onClick={onRefresh}>
            Compute Diagnostics
          </button>
        </div>
        <div className="kpi-sub">Click Compute Diagnostics to inspect 2PL IRT difficulty, cost Pareto frontier, and ECE calibration.</div>
      </div>
    );
  }

  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 16 }}>
      <div className="panel">
        <div className="panel-head">
          <h2 className="panel-title">IRT Item Difficulty vs Discrimination Scatter</h2>
          <span className="kpi-sub">
            log-likelihood={diagnostics.irt.log_likelihood.toFixed(1)} | items={diagnostics.irt.items.length}
          </span>
        </div>
        <IrtScatterChart items={diagnostics.irt.items} />
      </div>

      <div className="panel">
        <div className="panel-head">
          <h2 className="panel-title">Per-Task Subject Pass Matrix</h2>
        </div>
        <DomainHeatmapChart matrix={matrix} />
      </div>

      <div className="grid-2">
        <div className="panel">
          <div className="panel-head">
            <h2 className="panel-title">Cost-Accuracy Pareto Frontier</h2>
            <span className="pill ok">
              Frontier: {diagnostics.pareto.cost_frontier_ids.join(", ")}
            </span>
          </div>
          <CostParetoChart points={diagnostics.pareto.points} />
        </div>
        <div className="panel">
          <div className="panel-head">
            <h2 className="panel-title">Confidence Reliability Diagram</h2>
            <button className="btn" disabled={busy} onClick={onRefresh}>
              Recompute
            </button>
          </div>
          <CalibrationCurveChart calibration={diagnostics.calibration} />
        </div>
      </div>

      <div className="panel">
        <div className="panel-head">
          <h2 className="panel-title">Refusal & Calibration Summary</h2>
        </div>
        <table className="data-table">
          <thead>
            <tr>
              <th>Subject</th>
              <th>ECE</th>
              <th>Brier Score</th>
              <th>Refusal Precision</th>
              <th>Refusal Recall</th>
              <th>Refusal F1</th>
              <th>False Completion Rate</th>
            </tr>
          </thead>
          <tbody>
            {diagnostics.calibration.map((c) => (
              <tr key={c.subject_id}>
                <td className="mono">{c.subject_id}</td>
                <td className="mono">{c.ece.toFixed(4)}</td>
                <td className="mono">{c.brier_score.toFixed(4)}</td>
                <td className="mono">{(c.refusal_precision * 100).toFixed(1)}%</td>
                <td className="mono">{(c.refusal_recall * 100).toFixed(1)}%</td>
                <td className="mono">{c.refusal_f1.toFixed(3)}</td>
                <td className="mono">{(c.false_completion_rate * 100).toFixed(2)}%</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>

      <div className="panel">
        <div className="panel-head">
          <h2 className="panel-title">IRT Item Difficulty vs Discrimination Scatter</h2>
          <span className="kpi-sub">
            log-likelihood={diagnostics.irt.log_likelihood.toFixed(1)} | items={diagnostics.irt.items.length}
          </span>
        </div>
        <IrtScatterChart items={diagnostics.irt.items} />
      </div>

      <div className="panel">
        <div className="panel-head">
          <h2 className="panel-title">Per-Task Subject Pass Matrix</h2>
        </div>
        <DomainHeatmapChart matrix={matrix} />
      </div>

      <div className="grid-2">
        <div className="panel">
          <h3 className="panel-title" style={{ marginBottom: 10 }}>
            2PL IRT Latent Ability (theta)
          </h3>
          <table className="data-table">
            <thead>
              <tr>
                <th>Subject</th>
                <th>theta</th>
                <th>Raw Accuracy</th>
                <th>Items</th>
              </tr>
            </thead>
            <tbody>
              {diagnostics.irt.subjects.map((s) => (
                <tr key={s.subject_id}>
                  <td className="mono">{s.subject_id}</td>
                  <td className="mono">{s.theta.toFixed(3)}</td>
                  <td className="mono">{(s.raw_accuracy * 100).toFixed(1)}%</td>
                  <td className="mono">{s.items_answered}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>

        <div className="panel" style={{ maxHeight: 380, overflowY: "auto" }}>
          <div className="panel-head">
            <h3 className="panel-title">Hardest / Most Discriminating Tasks</h3>
            <span className="kpi-sub">
              non-discriminating={diagnostics.irt.non_discriminating_items}
            </span>
          </div>
          <table className="data-table">
            <thead>
              <tr>
                <th>Task ID</th>
                <th>Difficulty (b)</th>
                <th>Discrim (a)</th>
                <th>Pass Rate</th>
                <th>r_pb</th>
              </tr>
            </thead>
            <tbody>
              {[...diagnostics.irt.items]
                .sort((x, y) => y.difficulty_b - x.difficulty_b)
                .slice(0, 40)
                .map((it) => (
                  <tr key={it.task_id}>
                    <td className="mono">{it.task_id}</td>
                    <td className="mono">{it.difficulty_b.toFixed(2)}</td>
                    <td className="mono">{it.discrimination_a.toFixed(2)}</td>
                    <td className="mono">{(it.mean_pass_rate * 100).toFixed(0)}%</td>
                    <td className="mono">{it.point_biserial.toFixed(2)}</td>
                  </tr>
                ))}
            </tbody>
          </table>
        </div>
      </div>
    </div>
  );
};
