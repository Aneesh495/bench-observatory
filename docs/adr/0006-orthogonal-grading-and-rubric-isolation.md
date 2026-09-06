# ADR 0006: Separating Hard Correctness Verdicts from Optional Rubric Judges

- Status: Accepted
- Date: 2026-06-24

## Context

LLM-as-a-judge scores often reward polite formatting, verbose explanations, or superficial patch cleanliness even when tests fail or code silently returns hardcoded constants. Mixing preference scores into pass/fail grades destroys reproducibility.

## Decision

`GradingVerdict` keeps four distinct tracks (`Correctness`, `CompletionQuality`, `ResourceCost`, `Variance`) where `VerdictStatus` and `correctness_passed` depend strictly on deterministic hidden test execution, JSON Schema exact validation, or cited factual/refusal checks. Optional rubric preference scores (`RubricScore`) are recorded separately, calibrated against blinded human pairs (Cohen's kappa, Fleiss kappa, Kendall tau-b), and audited for high-preference failures (`analyze_rubric_hard_pass_drift`).

## Consequences

- Preference-only rubric changes never inflate `pass@k` or override failing assertions.
- Operators can rejudge style or clarity offline via `bo-cli rejudge` without touching correctness grades.
