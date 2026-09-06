# ADR 0005: Unbiased Pass@k Estimation Alongside Paired Confidence Intervals and Variance Decomposition

- Status: Accepted
- Date: 2026-06-24

## Context

Reporting a naive empirical sample pass rate (`passed / total`) or bare point estimate hides seed variance and overstates reliability when sampling `n > k` completions. Unpaired comparisons across models also suffer from high task-difficulty variance.

## Decision

`bo-stats` computes the Chen et al. unbiased estimator `pass@k = 1 - C(n - c, k) / C(n, k)` per task averaged across the split, Wilson 95% confidence intervals on pass proportions, deterministic ChaCha8 bootstrap CIs on paired differences, exact paired McNemar tests, Benjamini-Hochberg FDR adjustments across all pairwise model contrasts, 80%-power minimum detectable effect estimates, 2PL IRT task parameters, and one-way random-effects ANOVA variance decomposition (`ICC`).

## Consequences

- Model comparisons quantify seed instability separately from task difficulty.
- Campaigns require uniform paired task-by-seed execution matrices to compute valid McNemar statistics.
