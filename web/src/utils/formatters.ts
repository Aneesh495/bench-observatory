export function formatPct(val: number, digits = 1): string {
  return `${(val * 100).toFixed(digits)}%`;
}

export function formatUsd(val: number | null, digits = 4): string {
  if (val === null || Number.isNaN(val)) return "unknown";
  return `$${val.toFixed(digits)}`;
}

export function shortHash(hex: string, len = 12): string {
  if (!hex) return "";
  return hex.length <= len ? hex : `${hex.slice(0, len)}...`;
}

export function formatTokens(n: number): string {
  return n.toLocaleString();
}
