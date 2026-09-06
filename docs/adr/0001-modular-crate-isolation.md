# ADR 0001: Modular Workspace Separation Across Inference, Sandboxing, Grading, and Verification

- Status: Accepted
- Date: 2026-06-24

## Context

Benchmark harnesses frequently collapse prompt rendering, sandbox execution, test grading, and statistical summarization into one shared helper layer. That coupling creates hidden failure modes: adapters accidentally read reference tests, grading bugs appear to move model rankings without re-running models, and independent verification trusts the same code paths it is meant to audit.

## Decision

We split Bench Observatory into 10 Rust workspace crates (`bo-domain`, `bo-sandbox`, `bo-tasks`, `bo-leakage`, `bo-stats`, `bo-adapters`, `bo-grader`, `bo-evidence`, `bo-server`, `bo-cli`) and a separate TypeScript React frontend (`web/`). Crucially, `bo-adapters` receives only `PublicTaskView` (`starter_files`, `visible_tests`, `source_documents`, `output_schema`), whereas `bo-grader` reads `HiddenSpec` and runs post-submission checks inside fresh sandboxes.

## Consequences

- Candidate adapters have compile-time type isolation from hidden tests and oracle solutions.
- Grader changes and rubric changes can be re-evaluated (`rejudge` or `replay`) over captured signed artifacts without consuming fresh inference tokens.
- Compilation boundaries add boilerplate re-exports between domain schemas and adapters.
