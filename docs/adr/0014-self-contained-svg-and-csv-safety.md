# ADR 0014: Self-Contained SVG Visualizations and Formula-Safe CSV Exports in Web Observatory

- Status: Accepted
- Date: 2026-06-24

## Context

Third-party frontend charting packages often inflate bundle size, rely on brittle canvas globals, or introduce transitive security advisories. Additionally, exporting untrusted LLM candidate outputs or error messages to CSV exposes spreadsheet viewers to CSV formula injection (`=cmd|...`, `+`, `-`, `@`).

## Decision

All observatory charts (`PassAtKChart`, `PairedForestPlot`, `CostParetoChart`, `CalibrationCurveChart`, `IrtScatterChart`, `TokenCostBreakdownChart`, `PowerCurveChart`, `MutationMatrixChart`, `LatencyPercentileChart`, `VarianceIccChart`, `StabilityBreakdownChart`, `SubjectRadarCompareChart`, `SubjectErrorMixChart`) are authored as deterministic, accessible inline React SVG components with zero heavy charting dependencies. CSV exports pass every cell through `escapeCsvCell` in `web/src/utils/csvExport.ts` to neutralize leading formula prefixes.

## Consequences

- Production Web UI assets compile in ~550ms into ~91 kB gzipped JavaScript with deterministic SSR-safe SVG geometry.
- Security scanners and spreadsheet exports remain safe against untrusted candidate text injection.
