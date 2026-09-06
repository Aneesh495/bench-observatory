# ADR 0012: Programmatic Evaluation of G01 through G06 Acceptance Gates

- Status: Accepted
- Date: 2026-06-24

## Context

Manual checklist sign-offs for benchmark releases are error-prone and allow subtle regressions (such as dropping below 200 held-out tasks, skipping adversarial negative checks, or omitting false-completion coverage) to slip into tagged artifacts.

## Decision

`bo_evidence::gate_evaluator::evaluate_acceptance_gates` programmatically evaluates all 6 acceptance gates (`G01`..`G06`) against persisted evidence bundles, verifying held-out task count (>=200), domain diversity (all 5 domains), multi-subject paired runs (>=3 authorized subjects across multiple seeds), mutation & adversarial rejection coverage, offline reproducibility + verification passes, zero leakage + 6/6 negative controls rejected + inert sandbox probes, and non-zero false-completion demonstration coverage. Exposed via `bo-cli gates` and `/api/campaigns/{id}/gates`.

## Consequences

- Release staging and Web UI scorecards read the exact machine-verified gate payload rather than hardcoded release copy.
- Failing any single gate returns a non-zero exit code from `bo-cli gates` and blocks release publication.
