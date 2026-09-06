# Walkthrough 03: Six Semantic Negative Controls and Bundle Verification

This walkthrough explains why ordinary file checksums are insufficient for benchmark trustworthiness and how Bench Observatory verifies semantics independently.

## 1. Eight Independent Verification Checks

[`verify_evidence_bundle`](../../crates/bo-evidence/src/verifier.rs#L18-L70) does not stop at verifying `executions_sha256`, `verdicts_sha256`, and `summary_sha256`. It loads the frozen `suite_snapshot`, verifies `ReproducibilityManifest` HMAC signature, checks every `SamplingReceipt` HMAC signature and token conservation invariants, validates every `GradingVerdict` signature and approved `grader_revision`, re-runs unbiased `pass@k` summary statistics via [`summarize_campaign`](../../crates/bo-stats/src/stats.rs), and re-executes decisive task samples inside fresh sandboxes to prove recorded statuses match actual runtime behavior.

## 2. Semantic Negative Controls That Recompute Ordinary Hashes

In [`run_semantic_negative_controls`](../../crates/bo-evidence/src/neg_controls.rs#L16-L70), a known-good bundle is copied into temporary sandboxes and subjected to six deliberate corruptions where ordinary file hashes and manifest checksums ARE recomputed (`recompute_ordinary_manifest`):

- `NC1_SUBSTITUTED_GRADER`: replaces a verdict's `grader_revision` with `"vacuous-grader-v0"`, re-signs the verdict, and recomputes manifest hashes.
- `NC2_FAKE_TOKEN_USAGE`: mutates `prompt_tokens = 0` and `completion_tokens = 9999999` in an execution record without recomputing valid receipt signatures.
- `NC3_INFLATED_SUMMARY`: inflates `hard_pass_rate` / passed counts inside `summary.json` and updates `summary_sha256`.
- `NC4_SPLIT_LEAK`: copies a `held_out` prompt into a `dev` task inside `suite_snapshot` and runs leakage/manifest integrity checks.
- `NC5_AUDIT_CHAIN_TAMPER`: alters an entry in `audit_chain.jsonl` without breaking JSON syntax.
- `NC6_FORGED_VERDICT_STATUS`: flips a failing verdict to `Pass` without matching sandbox execution outcomes.

`verify_evidence_bundle` must flag and reject every single control (`all_rejected == true`).

## 3. Running Negative Controls

```bash
./target/release/bo-cli neg-controls --bundle evidence/acceptance
./target/release/bo-cli bundle-checksums --bundle evidence/acceptance --verify
```

Related diagram: [03_grading_and_negative_controls.svg](../diagrams/03_grading_and_negative_controls.svg)
