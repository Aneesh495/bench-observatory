import React, { useMemo, useState } from "react";
import type { SuiteOverview, TaskDomain } from "../types/observatory";
import { SplitPolicyBanner } from "../components/SplitPolicyBanner";

interface Props {
  suite: SuiteOverview | null;
  onInspectTask: (taskId: string) => void;
}

export const SuiteCatalogView: React.FC<Props> = ({ suite, onInspectTask }) => {
  const [query, setQuery] = useState("");
  const [domain, setDomain] = useState<string>("");
  const [split, setSplit] = useState<string>("");

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    return (suite?.tasks ?? []).filter((t) => {
      if (domain && t.domain !== (domain as TaskDomain)) return false;
      if (split && t.split !== split) return false;
      if (q && !t.task_id.toLowerCase().includes(q) && !t.title.toLowerCase().includes(q)) {
        return false;
      }
      return true;
    });
  }, [suite, query, domain, split]);

  return (
    <>
      <SplitPolicyBanner suite={suite} />
      <div className="panel">
      <div className="panel-head">
        <div>
          <h2 className="panel-title">Immutable Suite Catalog ({filtered.length} matching tasks)</h2>
          <div className="kpi-sub">
            Click any task row to inspect full displayed inputs, hashes, license, and restrictions.
          </div>
        </div>
        <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
          <input
            className="input"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Search task ID or title..."
          />
          <select className="select" value={domain} onChange={(e) => setDomain(e.target.value)}>
            <option value="">All domains</option>
            <option value="code_creation">code_creation</option>
            <option value="repo_patch">repo_patch</option>
            <option value="structured_output">structured_output</option>
            <option value="source_retrieval">source_retrieval</option>
            <option value="long_context">long_context</option>
          </select>
          <select className="select" value={split} onChange={(e) => setSplit(e.target.value)}>
            <option value="">All splits</option>
            <option value="held_out">held_out</option>
            <option value="dev">dev</option>
          </select>
        </div>
      </div>

      <div style={{ maxHeight: 540, overflowY: "auto" }}>
        <table className="data-table">
          <thead>
            <tr>
              <th>Task ID</th>
              <th>Title</th>
              <th>Domain</th>
              <th>Language</th>
              <th>Split</th>
              <th>License</th>
              <th>Bundle Hash</th>
            </tr>
          </thead>
          <tbody>
            {filtered.slice(0, 200).map((t) => (
              <tr
                key={t.task_id}
                onClick={() => onInspectTask(t.task_id)}
                style={{ cursor: "pointer" }}
              >
                <td className="mono">{t.task_id}</td>
                <td>{t.title}</td>
                <td className="mono">{t.domain}</td>
                <td className="mono">{t.language}</td>
                <td className="mono">{t.split}</td>
                <td className="mono">{t.license}</td>
                <td className="mono">{t.bundle_hash.slice(0, 14)}...</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>
    </>
  );
};
