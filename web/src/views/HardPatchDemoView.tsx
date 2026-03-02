import React from "react";
import type { HardPatchDemoResult } from "../types/observatory";

interface Props {
  demo: HardPatchDemoResult | null;
  onTriggerDemo: () => void;
  busy: boolean;
}

export const HardPatchDemoView: React.FC<Props> = ({ demo, onTriggerDemo, busy }) => {
  return (
    <div className="panel">
      <div className="panel-head">
        <div>
          <h2 className="panel-title">Hard Repository Patch Demonstration & False-Completion Audit</h2>
          <div className="kpi-sub">
            Compares two authorized model variants, a deterministic baseline, and a false-completion probe on{" "}
            <code>hard-patch-scheduler-001</code>
          </div>
        </div>
        <button className="btn primary" disabled={busy} onClick={onTriggerDemo}>
          {busy ? "Running Demo..." : "Run Hard Patch Demonstration"}
        </button>
      </div>

      {!demo ? (
        <div className="banner info">
          Trigger the demonstration to execute both model variants, the deterministic baseline, and the
          graded false-completion probe inside isolated sandboxes, replay hidden tests, and verify provenance.
        </div>
      ) : (
        <>
          <div className="grid-4" style={{ marginBottom: 14 }}>
            <div className="panel">
              <div className="kpi-label">Task ID</div>
              <div className="mono" style={{ marginTop: 6 }}>{demo.task_id}</div>
            </div>
            <div className="panel">
              <div className="kpi-label">Suite Merkle Root</div>
              <div className="mono" style={{ marginTop: 6 }}>{demo.suite_merkle_root.slice(0, 18)}...</div>
            </div>
            <div className="panel">
              <div className="kpi-label">False Completions Caught</div>
              <div className="kpi-value" style={{ color: "var(--warn)" }}>
                {demo.verdicts.filter((v) => v.false_completion_detected).length}
              </div>
            </div>
            <div className="panel">
              <div className="kpi-label">Independent Verification</div>
              <div className="kpi-value" style={{ color: demo.verification.passed ? "var(--pass)" : "var(--fail)" }}>
                {demo.verification.passed ? "PASS" : "FAIL"}
              </div>
            </div>
          </div>

          <div style={{ overflowX: "auto" }}>
            <table className="data-table">
              <thead>
                <tr>
                  <th>Subject</th>
                  <th>Independent Status</th>
                  <th>Replay Status</th>
                  <th>False Completion</th>
                  <th>Tokens</th>
                  <th>Cost (USD)</th>
                  <th>Wall (ms)</th>
                  <th>Mutation Score</th>
                  <th>Failure Diagnostics</th>
                </tr>
              </thead>
              <tbody>
                {demo.verdicts.map((v) => {
                  const replay = demo.independent_rerun_verdicts.find(
                    (r) => r.subject_id === v.subject_id
                  );
                  return (
                    <tr key={v.verdict_id}>
                      <td className="mono">{v.subject_id}</td>
                      <td>
                        <span className={`pill ${v.status === "pass" ? "ok" : "fail"}`}>
                          {v.status}
                        </span>
                      </td>
                      <td>
                        <span className={`pill ${replay?.status === "pass" ? "ok" : "fail"}`}>
                          {replay?.status ?? "n/a"}
                        </span>
                      </td>
                      <td>
                        {v.false_completion_detected ? (
                          <span className="pill warn">FALSE COMPLETION</span>
                        ) : (
                          <span className="mono">no</span>
                        )}
                      </td>
                      <td className="mono">{v.track_scores.total_tokens}</td>
                      <td className="mono">
                        {v.track_scores.cost_usd !== null
                          ? `$${v.track_scores.cost_usd.toFixed(6)}`
                          : "n/a"}
                      </td>
                      <td className="mono">{v.track_scores.wall_time_ms}</td>
                      <td className="mono">
                        {v.mutation_report
                          ? `${(v.mutation_report.mutation_score * 100).toFixed(0)}% (${v.mutation_report.mutants_killed}/${v.mutation_report.mutants_generated})`
                          : "n/a"}
                      </td>
                      <td className="mono" style={{ maxWidth: 360 }}>
                        {v.failure_reasons.length > 0 ? v.failure_reasons.join(" | ") : "none"}
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        </>
      )}
    </div>
  );
};
