import React from "react";

interface Props {
  task: Record<string, unknown> | null;
  onClose: () => void;
}

export const TaskDetailModal: React.FC<Props> = ({ task, onClose }) => {
  if (!task) return null;
  const taskId = String(task.task_id ?? "");
  const displayed = (task.displayed_input ?? {}) as Record<string, unknown>;
  const hashes = (task.hashes ?? {}) as Record<string, unknown>;
  const prov = (task.provenance ?? {}) as Record<string, unknown>;

  return (
    <div
      style={{
        position: "fixed",
        inset: 0,
        background: "rgba(5, 8, 12, 0.78)",
        display: "grid",
        placeItems: "center",
        zIndex: 50,
        padding: 20,
      }}
      onClick={onClose}
    >
      <div
        className="panel"
        style={{ maxWidth: 860, width: "100%", maxHeight: "88vh", overflowY: "auto" }}
        onClick={(e) => e.stopPropagation()}
      >
        <div className="panel-head">
          <div>
            <h2 className="panel-title">{String(displayed.title ?? taskId)}</h2>
            <div className="kpi-sub">
              {taskId} | domain={String(task.domain)} | split={String(task.split)} | license={String(prov.license)}
            </div>
          </div>
          <button className="btn" onClick={onClose}>
            Close
          </button>
        </div>
        <div className="kpi-label" style={{ marginBottom: 4 }}>Prompt</div>
        <div className="code-block" style={{ marginBottom: 12 }}>
          {String(displayed.prompt ?? "")}
        </div>
        <div className="kpi-label" style={{ marginBottom: 4 }}>Cryptographic Hashes</div>
        <div className="code-block" style={{ marginBottom: 12 }}>
          {JSON.stringify(hashes, null, 2)}
        </div>
        <div className="kpi-label" style={{ marginBottom: 4 }}>Full Immutable Bundle JSON</div>
        <div className="code-block">
          {JSON.stringify(task, null, 2)}
        </div>
      </div>
    </div>
  );
};
