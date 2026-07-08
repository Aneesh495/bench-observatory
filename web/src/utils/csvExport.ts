import type { AcceptanceGateReport, GradingVerdict, VerdictWithExecution } from "../types/observatory";

/**
 * Neutralizes spreadsheet formula injection (=, +, -, @, tab, CR) when exporting
 * untrusted candidate output or failure descriptions into CSV files.
 */
export function escapeCsvCell(raw: unknown): string {
  const str = raw === null || raw === undefined ? "" : String(raw);
  const safe = /^[=+\-@\t\r]/.test(str) ? `'${str}` : str;
  if (/[",\n\r]/.test(safe)) {
    return `"${safe.replace(/"/g, '""')}"`;
  }
  return safe;
}

export function buildCsvDocument(headers: string[], rows: unknown[][]): string {
  const headLine = headers.map(escapeCsvCell).join(",");
  const bodyLines = rows.map((row) => row.map(escapeCsvCell).join(","));
  return [headLine, ...bodyLines].join("\r\n") + "\r\n";
}

export function triggerCsvDownload(filename: string, csvText: string): void {
  const blob = new Blob([csvText], { type: "text/csv;charset=utf-8;" });
  const url = URL.createObjectURL(blob);
  const link = document.createElement("a");
  link.href = url;
  link.download = filename;
  link.click();
  URL.revokeObjectURL(url);
}

export function verdictsToCsv(items: VerdictWithExecution[]): string {
  const headers = [
    "task_id",
    "domain",
    "subject_id",
    "model_version",
    "seed",
    "status",
    "error_category",
    "refusal_class",
    "false_completion_detected",
    "correctness_passed",
    "partial_credit",
    "edit_quality_score",
    "wall_time_ms",
    "total_tokens",
    "cost_usd",
    "failure_reasons",
  ];
  const rows = items.map(({ verdict: v }: { verdict: GradingVerdict }) => [
    v.task_id,
    v.domain,
    v.subject_id,
    v.model_version,
    v.seed,
    v.status,
    v.error_category,
    v.refusal_class,
    v.false_completion_detected,
    v.track_scores.correctness_passed,
    v.track_scores.partial_credit.toFixed(4),
    v.track_scores.edit_quality_score.toFixed(4),
    v.track_scores.wall_time_ms,
    v.track_scores.total_tokens,
    v.track_scores.cost_usd ?? "unknown",
    v.failure_reasons.join(" | "),
  ]);
  return buildCsvDocument(headers, rows);
}

export function gatesToCsv(report: AcceptanceGateReport): string {
  const headers = [
    "campaign_id",
    "suite_id",
    "gate_id",
    "title",
    "passed",
    "observed_metric",
    "threshold_requirement",
    "detail",
  ];
  const rows = report.gates.map((g) => [
    report.campaign_id,
    report.suite_id,
    g.gate_id,
    g.title,
    g.passed,
    g.observed_metric,
    g.threshold_requirement,
    g.detail,
  ]);
  return buildCsvDocument(headers, rows);
}
