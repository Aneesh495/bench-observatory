# Performance and Evaluation Measurements

All figures below were measured directly on Apple Silicon macOS using `./target/release/bo-cli` at commit `5a98a62` against suite `observatory-v1` (Merkle root `4310e9c9e0a9555109ec184aec6ad8aba313dfc9d0c4f5b318a316b88c58b187`).

## 1. End-to-End Execution Timings

| Workflow | Command | Scope | Wall Time | Result |
| --- | --- | --- | ---: | --- |
| Suite bootstrap | `bo-cli bootstrap` | 902 tasks (24 dev, 878 held-out) | 0.275 s | Sealed Merkle root verified |
| Oracle verification | `bo-cli verify-oracle` | All 902 tasks across 6 runtimes | 15.910 s | 902 / 902 passed (`all_passed=true`) |
| Hard-patch demo | `bo-cli demo` | `hard-patch-scheduler-001` x 4 subjects | 2.950 s | 4 receipts, 1 false completion caught |
| Demo verification | `bo-cli verify --bundle evidence/first-demo` | 8 integrity & re-grade checks | 0.348 s | 8 / 8 checks passed (`mismatches=0`) |
| Full held-out campaign | `bo-cli acceptance` | 878 tasks x 4 subjects x 3 seeds (10,536 runs) | 447.17 s | 10,536 signed verdicts & receipts |
| Acceptance verification | `bo-cli verify --bundle evidence/acceptance` | 10,536 receipts + 36 decisive re-grades | 2.883 s | 8 / 8 checks passed (`mismatches=0`) |
| Negative controls | `bo-cli neg-controls --bundle evidence/acceptance` | 6 semantic tampering mutations | 19.495 s | 6 / 6 controls rejected |
| Inert sandbox probes | `bo-cli sandbox-probes` | 5 isolation & budget probes | < 1 s | 5 / 5 probes passed |

Caching per-task adversarial checks (`known_wrong_rejected` and `mutation_score`) across paired subjects and repeated seeds eliminated redundant re-execution while retaining 100% of independent hidden test execution per task.

## 2. Held-Out Acceptance Results (`acceptance-held-out-v1`)

The held-out campaign evaluates four offline authorized subject configurations (`det-baseline`, `local-retrieval-pro`, `local-synth-fast`, `local-synth-beam`) across all 878 `held_out` tasks and 3 seeds (`n = 2634` paired executions per subject; total `10,536` runs). External commercial model endpoints were not executed in offline verification and have zero fabricated metrics.

### Subject Metrics & Uncertainty

| Subject | Model Ver | Pass Rate | pass@1 (95% Bootstrap CI) | pass@2 | pass@3 | Partial Credit | Rubric | Cost (USD) | Mean Wall (ms) | p95 Wall (ms) | False Completions |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `local-synth-beam` | 1.2.0 | 0.944 (2486/2634) | 0.944 [0.930, 0.957] | 0.968 | 0.970 | 0.968 | 0.934 | $1.7983 | 57.0 | 99 | 23 (0.87%) |
| `local-synth-fast` | 1.0.0 | 0.657 (1730/2634) | 0.657 [0.637, 0.676] | 0.868 | 0.938 | 0.745 | 0.849 | $0.5705 | 57.5 | 104 | 146 (5.54%) |
| `local-retrieval-pro` | 1.1.0 | 0.563 (1482/2634) | 0.563 [0.533, 0.591] | 0.633 | 0.666 | 0.681 | 0.845 | $1.0356 | 60.6 | 108 | 380 (14.43%) |
| `det-baseline` | 1.0.0 | 0.007 (18/2634) | 0.007 [0.002, 0.013] | 0.007 | 0.007 | 0.281 | 0.706 | $0.0000 | 30.4 | 58 | 0 (0.00%) |

### Domain Pass Rates (`acceptance-held-out-v1`)

| Subject | `code_creation` | `repo_patch` | `structured_output` | `source_retrieval` | `long_context` |
| --- | ---: | ---: | ---: | ---: | ---: |
| `local-synth-beam` | 100.00% | 96.75% | 91.18% | 75.64% | 97.06% |
| `local-synth-fast` | 77.60% | 59.49% | 71.57% | 51.28% | 59.56% |
| `local-retrieval-pro` | 52.60% | 0.00% | 97.79% | 88.46% | 98.77% |
| `det-baseline` | 2.34% | 0.00% | 0.00% | 0.00% | 0.00% |

### Paired Significance, Power, ANOVA Stability, and Calibration

- **Paired McNemar + Benjamini-Hochberg FDR (`power-analysis`)**: All 6 pairwise comparisons over `n = 2634` paired observations are statistically significant after BH adjustment (`80%` power minimum detectable effect size between `0.0309` and `0.0528`).
  - `local-synth-beam` vs `local-synth-fast`: `+0.2870` `[0.2680, 0.3075]` (`800` A-only wins vs `44` B-only wins, `chi2 = 675.39`, `p = 7.49e-149`).
  - `local-retrieval-pro` vs `local-synth-beam`: `-0.3812` `[-0.4024, -0.3626]` (`79` A-only vs `1083` B-only, `chi2 = 865.76`, `p = 3.08e-190`).
  - `local-retrieval-pro` vs `local-synth-fast`: `-0.0942` `[-0.1215, -0.0672]` (`471` A-only vs `719` B-only, `chi2 = 51.27`, `p = 8.11e-13`).
- **Random-effects variance (`variance-anova`) & multi-seed stability (`stability-matrix`)**:
  - `det-baseline`: ICC `1.000`, `0` seed-flaky tasks (`6` always pass, `872` always fail).
  - `local-retrieval-pro`: ICC `0.713`, `186` seed-flaky tasks (`21.18%`), `124` false-completion trap tasks.
  - `local-synth-beam`: ICC `0.535`, `65` seed-flaky tasks (`7.40%`), `8` false-completion trap tasks, `787` always pass, `18` always fail.
  - `local-synth-fast`: ICC `0.064`, `556` seed-flaky tasks (`63.33%`), `11` false-completion trap tasks (`103` sandbox policy violations across runs).
- **Calibration & Refusal Accuracy (`diagnostics`)**:
  - `local-synth-beam`: ECE `0.0857`, Brier `0.0286`, Refusal F1 `0.9459` (`70` correct refusals, `8` missed refusals).
  - `local-synth-fast`: ECE `0.2591`, Brier `0.1562`, Refusal F1 `0.6780` (`40` correct refusals, `38` missed refusals).
  - `local-retrieval-pro`: ECE `0.3443`, Brier `0.2264`, Refusal F1 `1.0000` (`78` correct refusals, `0` missed).
  - `det-baseline`: ECE `0.6995`, Brier `0.4934`, Refusal F1 `1.0000` (`78` correct refusals).

## 3. Quality, Leakage, and Grader Rigor

- **Mutation & Known-Wrong Rejection (`G03`)**: Mean mutation detection score across all graded tasks is `0.8251` (above `0.50` threshold), and `known_wrong_all_rejected=true` across every held-out task. Blinded human review panel (`blinded-panel-v1`, 12 paired comparisons) measured pairwise agreement `0.917`, Cohen's kappa `0.824`, Spearman rho `0.986`, MAE `0.0358`.
- **Leakage & Containment Transparency (`G05`)**: `leakage-audit` reported `passed=true`, `exact_duplicates=0`, `held_out_leaks=0`, and `cutoff_violations=0`. Within-split parameterized generator families produced `1158` high-similarity near-duplicate warnings (`lc-dep-*` and sibling templates), and `containment-scan` flagged `170` cross-split pairs (`>= 0.65` normalized 5-gram containment) driven by shared task framing sentences across prompts.
- **Unfavorable / Weak Outcomes Observed**:
  - `local-retrieval-pro` scored `0.00%` across all `repo_patch` tasks, recorded `380` false completions (`14.43%`), and trailed `local-synth-fast` overall despite outperforming every other subject on `source_retrieval` (`88.46%`) and `long_context` (`98.77%`).
  - `local-synth-beam` dropped to `75.64%` on `source_retrieval` and committed `23` false completions plus `8` missed refusals.
  - `det-baseline` solved only `0.68%` (`18/2634`) overall (`2.34%` on `code_creation`, `0.00%` across all four other domains).
  - `local-synth-fast` exhibited severe seed instability (`63.33%` flaky tasks, ICC `0.064`), `146` false completions, and `103` sandbox policy violations.
  - Host sandboxing relies on OS process isolation (`env_clear`, working directory bounds, killpg timeout, static import checks) when running directly on macOS or Linux without an external container runtime; exported OCI/seccomp profiles target Linux deployment (`docs/SECURITY_SANDBOX.md`).
