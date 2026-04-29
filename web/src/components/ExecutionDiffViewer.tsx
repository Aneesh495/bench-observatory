import React from "react";

interface Props {
  patchText: string | null;
  rawResponse: string;
}

export const ExecutionDiffViewer: React.FC<Props> = ({ patchText, rawResponse }) => {
  const source = patchText && patchText.trim().length > 0 ? patchText : rawResponse;
  if (!source) {
    return <div className="kpi-sub">No patch or output payload recorded.</div>;
  }

  return (
    <div className="code-block" style={{ maxHeight: 240, overflowY: "auto" }}>
      {source.split("\n").map((line, idx) => {
        const bg = line.startsWith("+")
          ? "rgba(34, 197, 94, 0.14)"
          : line.startsWith("-")
            ? "rgba(239, 68, 68, 0.14)"
            : line.startsWith("@@")
              ? "rgba(56, 189, 248, 0.12)"
              : undefined;
        return (
          <div key={idx} style={{ background: bg, padding: "0 4px" }}>
            {line || " "}
          </div>
        );
      })}
    </div>
  );
};
