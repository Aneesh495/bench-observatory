# Walkthrough 04: Re-Judging, Snapshot Replay, Crash Recovery, and Paired Statistical Audit

This walkthrough covers post-campaign auditing, zero-cost judge iteration, crash recovery from truncated logs, and statistical separation analysis.

## 1. Zero-Token Rejudge vs Sandbox Replay

Once `executions.jsonl` captures candidate code and signed `SamplingReceipt`s, operators can run two distinct workflows without calling inference endpoints again:

1. **Judge-Only Rejudge**: `bo-cli rejudge --bundle evidence/acceptance --judge-id rubric-v2` runs updated rubric scoring (`score_rubric`) over existing submissions while leaving hard binary pass/fail verdicts untouched. [`analyze_rubric_hard_pass_drift`](../../crates/bo-grader/src/judge_calibration.rs) quantifies whether subjective rubric scores conflict with hidden test verdicts.
2. **Budgeted Sandbox Replay**: `bo-cli replay --bundle evidence/acceptance --task-id <id> --subject-id <subj> --seed <seed>` reconstructs the exact workspace from `suite_snapshot` and re-executes the captured submission against hidden tests.

## 2. Crash Recovery and Tail Truncation

Long multi-seed runs update `checkpoint.json` atomically after each completed `(task_id, subject_id, seed)` tuple. If a run is interrupted mid-flush, [`audit_and_recover_bundle`](../../crates/bo-evidence/src/recovery.rs) (`bo-cli recover --bundle <dir> --apply`) removes trailing malformed JSON lines from `executions.jsonl` and `verdicts.jsonl` and reconciles `checkpoint.json` against verified verdicts cleanly.

## 3. Statistical Separation, Power, and Variance Attribution

[`analyze_paired_power_and_fdr`](../../crates/bo-stats/src/power.rs), [`compute_subject_variance_decomposition`](../../crates/bo-stats/src/mixed_effects.rs), [`evaluate_pareto_efficiency`](../../crates/bo-stats/src/cost_pareto.rs), and [`compute_paired_effect_size`](../../crates/bo-stats/src/bootstrap_diff.rs) attribute observed score differences cleanly between true task capability vs random seed noise (`ICC`), adjust pairwise McNemar tests via Benjamini-Hochberg FDR, and report 80%-power minimum detectable effects.

```bash
./target/release/bo-cli power-analysis --bundle evidence/acceptance
./target/release/bo-cli stability-matrix --bundle evidence/acceptance
./target/release/bo-cli variance-anova --bundle evidence/acceptance
./target/release/bo-cli gates --bundle evidence/acceptance --table
```

Related diagram: [04_statistical_pipeline.svg](../diagrams/04_statistical_pipeline.svg)
