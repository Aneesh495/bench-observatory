import React, { useState } from "react";
import { ExecutionDiffViewer } from "../components/ExecutionDiffViewer";
import type {
  GradingVerdict,
  TaskDomain,
  VerdictStatus,
  VerdictWithExecution,
} from "../types/observatory";

interface Props {
  campaignId: string | null;
  verdicts: VerdictWithExecution[];
  subjects: string[];
  onFilter: (opts: {
    subjectId?: string;
    domain?: TaskDomain;
    status?: VerdictStatus;
    falseCompletionOnly?: boolean;
  }) => void;
  onReplay: (taskId: string, subjectId: string, seed: number) => Promise<GradingVerdict | null>;
  onRejudge: (judgeId: string) => void;
  busy: boolean;
}

export const FailuresAndReplayView: React.FC<Props> = ({
  campaignId,
  verdicts,
  subjects,
  onFilter,
  onReplay,
  onRejudge,
  busy,
}) => {
  const [subjectId, setSubjectId] = useState("");
  const [domain, setDomain] = useState<string>("");
  const [status, setStatus] = useState<string>("");
  const [falseOnly, setFalseOnly] = useState(false);
  const [selected, setSelected] = useState<VerdictWithExecution | null>(null);
  const [replayResult, setReplayResult] = useState<GradingVerdict | null>(null);
  const [judgeId, setJudgeId] = useState("rubric-strict-v2");

  const applyFilter = () => {
    onFilter({
      subjectId: subjectId || undefined,
      domain: (domain || undefined) as TaskDomain | undefined,
      status: (status || undefined) as VerdictStatus | undefined,
      falseCompletionOnly: falseOnly,
    });
  };

  if (!campaignId) {
    return <div className="panel">Load or run a campaign to inspect executions and failures.</div>;
  }

  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 16 }}>
      <div className="panel">
        <div className="panel-head">
          <h2 className="panel-title">Failure, Refusal & Provenance Inspector</h2>
          <div style={{ display: "flex", gap: 8, alignItems: "center", flexWrap: "wrap" }}>
            <input
              className="input"
              value={judgeId}
              onChange={(e) => setJudgeId(e.target.value)}
              placeholder="Judge ID"
            />
            <button className="btn" disabled={busy} onClick={() => onRejudge(judgeId)}>
              Judge-Only Rejudge
            </button>
          </div>
        </div>
        <div style={{ display: "flex", gap: 10, flexWrap: "wrap", alignItems: "center" }}>
          <select className="select" value={subjectId} onChange={(e) => setSubjectId(e.target.value)}>
            <option value="">All subjects</option>
            {subjects.map((s) => (
              <option key={s} value={s}>{s}</option>
            ))}
          </select>
          <select className="select" value={domain} onChange={(e) => setDomain(e.target.value)}>
            <option value="">All domains</option>
            <option value="code_creation">code_creation</option>
            <option value="repo_patch">repo_patch</option>
            <option value="structured_output">structured_output</option>
            <option value="source_retrieval">source_retrieval</option>
            <option value="long_context">long_context</option>
          </select>
          <select className="select" value={status} onChange={(e) => setStatus(e.target.value)}>
            <option value="">All statuses</option>
            <option value="pass">pass</option>
            <option value="fail">fail</option>
            <option value="refused">refused</option>
            <option value="env_error">env_error</option>
            <option value="blocked">blocked</option>
          </select>
          <label style={{ display: "inline-flex", gap: 6, alignItems: "center", fontSize: 13 }}>
            <input
              type="checkbox"
              checked={falseOnly}
              onChange={(e) => setFalseOnly(e.target.checked)}
            />
            False completions only
          </label>
          <button className="btn primary" disabled={busy} onClick={applyFilter}>
            Filter Records
          </button>
        </div>
      </div>

      <div className="grid-2">
        <div className="panel" style={{ maxHeight: 540, overflowY: "auto" }}>
          <h3 className="panel-title" style={{ marginBottom: 10 }}>
            Verdict Stream ({verdicts.length})
          </h3>
          <table className="data-table">
            <thead>
              <tr>
                <th>Task</th>
                <th>Subject</th>
                <th>Seed</th>
                <th>Status</th>
                <th>Category</th>
              </tr>
            </thead>
            <tbody>
              {verdicts.map((item) => {
                const v = item.verdict;
                const isActive = selected?.verdict.verdict_id === v.verdict_id;
                return (
                  <tr
                    key={v.verdict_id}
                    onClick={() => {
                      setSelected(item);
                      setReplayResult(null);
                    }}
                    style={{
                      cursor: "pointer",
                      background: isActive ? "var(--accent-soft)" : undefined,
                    }}
                  >
                    <td className="mono">{v.task_id}</td>
                    <td className="mono">{v.subject_id}</td>
                    <td className="mono">{v.seed}</td>
                    <td>
                      <span className={`pill ${v.status === "pass" ? "ok" : v.status === "refused" ? "warn" : "fail"}`}>
                        {v.status}
                      </span>
                    </td>
                    <td className="mono">{v.error_category}</td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>

        <div className="panel">
          {!selected ? (
            <div className="kpi-sub">Click any verdict row on the left to inspect provenance, tool calls, and replay.</div>
          ) : (
            <div style={{ display: "flex", flexDirection: "column", gap: 10 }}>
              <div className="panel-head" style={{ marginBottom: 0 }}>
                <h3 className="panel-title">{selected.verdict.task_id}</h3>
                <button
                  className="btn primary"
                  disabled={busy}
                  onClick={async () => {
                    const rv = await onReplay(
                      selected.verdict.task_id,
                      selected.verdict.subject_id,
                      selected.verdict.seed
                    );
                    if (rv) setReplayResult(rv);
                  }}
                >
                  Budgeted Sandbox Replay
                </button>
              </div>
              <div className="mono">
                Subject: {selected.verdict.subject_id} | Seed: {selected.verdict.seed} | Grader:{" "}
                {selected.verdict.grader_revision}
              </div>
              <div className="mono">
                Refusal: {selected.verdict.refusal_class} | False Completion:{" "}
                {String(selected.verdict.false_completion_detected)}
              </div>
              {selected.verdict.failure_reasons.length > 0 && (
                <div className="code-block">
                  {selected.verdict.failure_reasons.join("\n")}
                </div>
              )}
              {selected.execution?.submission.tool_trace &&
                selected.execution.submission.tool_trace.length > 0 && (
                  <div>
                    <div className="kpi-label" style={{ marginBottom: 4 }}>Repo Tool Trace</div>
                    <div className="code-block">
                      {selected.execution.submission.tool_trace
                        .map(
                          (t) =>
                            `#${t.step_index} ${t.tool}(${t.target}) allowed=${t.allowed} ${t.duration_ms}ms: ${t.note}`
                        )
                        .join("\n")}
                    </div>
                  </div>
                )}
              {selected.execution && (
                <div>
                  <div className="kpi-label" style={{ marginBottom: 4 }}>Candidate Patch / Output Diff</div>
                  <ExecutionDiffViewer
                    patchText={selected.execution.submission.unified_patch}
                    rawResponse={selected.execution.submission.raw_response}
                  />
                </div>
              )}
              {selected.execution && (
                <div>
                  <div className="kpi-label" style={{ marginBottom: 4 }}>
                    Sampling Receipt ({selected.execution.submission.receipt.receipt_id})
                  </div>
                  <div className="code-block">
                    {JSON.stringify(selected.execution.submission.receipt, null, 2)}
                  </div>
                </div>
              )}
              {replayResult && (
                <div className="banner info">
                  <strong>Sandbox Replay Verdict:</strong> status={replayResult.status},
                  partial={replayResult.track_scores.partial_credit.toFixed(2)},
                  sig={replayResult.signature_hex.slice(0, 16)}...
                </div>
              )}
            </div>
          )}
        </div>
      </div>
    </div>
  );
};
