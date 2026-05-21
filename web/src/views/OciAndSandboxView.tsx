import React, { useState } from "react";
import type { OciBundleExport, TaskListItem } from "../types/observatory";

interface Props {
  tasks: TaskListItem[];
  ociExport: OciBundleExport | null;
  onInspectOci: (taskId: string) => void;
  busy: boolean;
}

export const OciAndSandboxView: React.FC<Props> = ({
  tasks,
  ociExport,
  onInspectOci,
  busy,
}) => {
  const [selectedTaskId, setSelectedTaskId] = useState(
    tasks[0]?.task_id ?? "hard-patch-scheduler-001"
  );

  return (
    <div className="panel">
      <div className="panel-head">
        <div>
          <h2 className="panel-title">OCI Runtime Specification & Sandbox Isolation Inspector</h2>
          <div className="kpi-sub">
            Generates and validates OCI v1.0.2 runtime bundles (network namespace isolation, rlimits, read-only rootfs)
          </div>
        </div>
        <div style={{ display: "flex", gap: 8, alignItems: "center", flexWrap: "wrap" }}>
          <select
            className="select"
            value={selectedTaskId}
            onChange={(e) => setSelectedTaskId(e.target.value)}
          >
            {tasks.slice(0, 80).map((t) => (
              <option key={t.task_id} value={t.task_id}>
                {t.task_id} ({t.language})
              </option>
            ))}
          </select>
          <button
            className="btn primary"
            disabled={busy || !selectedTaskId}
            onClick={() => onInspectOci(selectedTaskId)}
          >
            Inspect OCI Spec
          </button>
        </div>
      </div>

      {!ociExport ? (
        <div className="kpi-sub">Select a task and click Inspect OCI Spec to generate its validated config.json.</div>
      ) : (
        <div style={{ display: "flex", flexDirection: "column", gap: 10 }}>
          <div className="banner info">
            <strong>Task:</strong> {ociExport.task_id} | <strong>Config SHA-256:</strong>{" "}
            <code>{ociExport.config_sha256.slice(0, 20)}...</code> |{" "}
            <strong>Host OCI Runtime:</strong> {ociExport.oci_runtime_available ?? "none (portable Unix rlimit isolation mode)"}
          </div>
          <div className="code-block" style={{ maxHeight: 460, overflowY: "auto" }}>
            {JSON.stringify(ociExport.spec, null, 2)}
          </div>
        </div>
      )}
    </div>
  );
};
