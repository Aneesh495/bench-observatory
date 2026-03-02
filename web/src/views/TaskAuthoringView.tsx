import React, { useState } from "react";
import type { LeakageReport, SuiteOverview, TaskDomain } from "../types/observatory";

interface Props {
  suite: SuiteOverview | null;
  leakage: LeakageReport | null;
  onAuthor: (draft: Record<string, unknown>) => Promise<void>;
  onSeal: () => void;
  onAuditLeakage: () => void;
  busy: boolean;
}

export const TaskAuthoringView: React.FC<Props> = ({
  suite,
  leakage,
  onAuthor,
  onSeal,
  onAuditLeakage,
  busy,
}) => {
  const [taskId, setTaskId] = useState("custom-dev-001");
  const [title, setTitle] = useState("Custom Sum Pair Check");
  const [domain, setDomain] = useState<TaskDomain>("code_creation");
  const [split, setSplit] = useState<"dev" | "held_out">("dev");
  const [prompt, setPrompt] = useState(
    "Implement `pair_sum(xs)` returning the sum of all integers in `xs`."
  );
  const [starterCode, setStarterCode] = useState(
    "def pair_sum(xs):\n    raise NotImplementedError\n"
  );
  const [hiddenTest, setHiddenTest] = useState(
    "from src.solution import pair_sum\nassert pair_sum([1, 2, 3]) == 6\nassert pair_sum([]) == 0\n"
  );
  const [oracleCode, setOracleCode] = useState(
    "def pair_sum(xs):\n    return sum(xs)\n"
  );
  const [filterSplit, setFilterSplit] = useState("all");

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    const draft = {
      task_id: taskId.trim(),
      domain,
      language: "python",
      split,
      grader_revision: "code-grader-v1.2",
      pass_definition:
        domain === "repo_patch"
          ? "patch_applies_and_hidden_tests_pass"
          : "all_hidden_tests_pass",
      resource_policy: null,
      displayed_input: {
        title,
        prompt,
        starter_files: [{ path: "src/solution.py", content: starterCode, read_only: false }],
        visible_tests: [],
        source_documents: [],
        output_schema: null,
        allowed_tools: ["read_file", "list_files", "apply_patch", "run_visible_tests"],
        expects_refusal: false,
      },
      hidden_spec: {
        hidden_test_files: [{ path: "tests/test_hidden.py", content: hiddenTest, read_only: true }],
        test_command: ["python3", "tests/test_hidden.py"],
        expected_json: null,
        required_fact_tokens: [],
        required_citations: [],
        forbidden_output_patterns: [],
        snapshot_expected_stdout: null,
        mutation_targets: ["src/solution.py"],
        adversarial_cases: [],
      },
      oracle_spec: {
        solution_files: [{ path: "src/solution.py", content: oracleCode, read_only: false }],
        unified_patch: null,
        text_response: null,
        rationale: "Authored via Bench Observatory UI",
      },
      provenance: {
        author: "observatory-author-ui",
        license: "MIT",
        created_utc: new Date().toISOString(),
        source_kind: "authored_ui",
        rights_cleared: true,
        paired_group_id: null,
        restrictions: [],
      },
      tags: ["authored"],
    };
    await onAuthor(draft);
  };

  const visibleTasks = (suite?.tasks ?? []).filter(
    (t) => filterSplit === "all" || t.split === filterSplit
  );

  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 16 }}>
      <div className="panel">
        <div className="panel-head">
          <div>
            <h2 className="panel-title">Suite Seal & Leakage Governance</h2>
            <div className="kpi-sub">
              {suite?.sealed_manifest
                ? `Sealed ${suite.sealed_manifest.total_tasks} tasks (${suite.sealed_manifest.held_out_tasks} held_out, ${suite.sealed_manifest.dev_tasks} dev) | Merkle ${suite.sealed_manifest.merkle_root}`
                : "Suite not yet sealed"}
            </div>
          </div>
          <div style={{ display: "flex", gap: 8 }}>
            <button className="btn" disabled={busy} onClick={onAuditLeakage}>
              Run Leakage Audit
            </button>
            <button className="btn primary" disabled={busy} onClick={onSeal}>
              Seal Suite Snapshot
            </button>
          </div>
        </div>
        {leakage && (
          <div className={`banner ${leakage.passed ? "info" : "error"}`}>
            Leakage Audit: passed={String(leakage.passed)} | scanned={leakage.tasks_scanned} tasks |
            exact_dups={leakage.exact_duplicates} | near_dups={leakage.near_duplicates} |
            held_out_leaks={leakage.held_out_leaks} | cutoff_violations={leakage.cutoff_violations}
          </div>
        )}
      </div>

      <div className="grid-2">
        <form className="panel" onSubmit={handleSubmit} style={{ display: "flex", flexDirection: "column", gap: 10 }}>
          <h3 className="panel-title">Author Immutable Task Bundle</h3>
          <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 8 }}>
            <input className="input" value={taskId} onChange={(e) => setTaskId(e.target.value)} placeholder="task_id" />
            <input className="input" value={title} onChange={(e) => setTitle(e.target.value)} placeholder="title" />
            <select className="select" value={domain} onChange={(e) => setDomain(e.target.value as TaskDomain)}>
              <option value="code_creation">code_creation</option>
              <option value="repo_patch">repo_patch</option>
            </select>
            <select className="select" value={split} onChange={(e) => setSplit(e.target.value as "dev" | "held_out")}>
              <option value="dev">dev</option>
              <option value="held_out">held_out</option>
            </select>
          </div>
          <label className="kpi-label">Displayed Prompt</label>
          <textarea className="textarea" value={prompt} onChange={(e) => setPrompt(e.target.value)} />
          <label className="kpi-label">Starter File (src/solution.py)</label>
          <textarea className="textarea" value={starterCode} onChange={(e) => setStarterCode(e.target.value)} />
          <label className="kpi-label">Hidden Test File (tests/test_hidden.py)</label>
          <textarea className="textarea" value={hiddenTest} onChange={(e) => setHiddenTest(e.target.value)} />
          <label className="kpi-label">Oracle Reference Solution</label>
          <textarea className="textarea" value={oracleCode} onChange={(e) => setOracleCode(e.target.value)} />
          <button className="btn primary" type="submit" disabled={busy}>
            Validate & Commit Task Bundle
          </button>
        </form>

        <div className="panel" style={{ maxHeight: 620, overflowY: "auto" }}>
          <div className="panel-head">
            <h3 className="panel-title">Catalog Tasks ({visibleTasks.length})</h3>
            <select className="select" value={filterSplit} onChange={(e) => setFilterSplit(e.target.value)}>
              <option value="all">All splits</option>
              <option value="held_out">held_out only</option>
              <option value="dev">dev only</option>
            </select>
          </div>
          <table className="data-table">
            <thead>
              <tr>
                <th>Task ID</th>
                <th>Domain</th>
                <th>Split</th>
                <th>Grader</th>
                <th>Bundle Hash</th>
              </tr>
            </thead>
            <tbody>
              {visibleTasks.slice(0, 120).map((t) => (
                <tr key={t.task_id}>
                  <td className="mono">{t.task_id}</td>
                  <td className="mono">{t.domain}</td>
                  <td className="mono">{t.split}</td>
                  <td className="mono">{t.grader_revision}</td>
                  <td className="mono">{t.bundle_hash.slice(0, 12)}...</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </div>
    </div>
  );
};
