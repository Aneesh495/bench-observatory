# Data Contracts and Artifact Schemas

All persisted artifacts use versioned JSON or newline-delimited JSON (`.jsonl`) schemas defined in [`crates/bo-domain`](../crates/bo-domain/src/lib.rs).

![Seal and Provenance](diagrams/05_seal_and_provenance.svg)

## 1. Suite Artifacts (`data/observatory-suite/`)

- `suite_meta.json`: Suite identifier (`observatory-v1`) and creation metadata.
- `tasks/<task_id>.json`: `TaskBundle` (`schema_version = "bo.task.v1"`), containing `displayed_input`, `hidden_spec`, `oracle_spec`, `provenance` (`rights_cleared`, `license`, `created_utc`, `paired_group_id`), and canonical `hashes` (`input_hash`, `hidden_hash`, `oracle_hash`, `grader_hash`, `bundle_hash`).
- `sealed_manifest.json`: `SealedSuiteManifest` binding `total_tasks`, `dev_tasks`, `held_out_tasks`, binary SHA-256 `merkle_root`, ordered `SealedTaskRecord` hashes, and an HMAC-SHA256 `signature_hex`.

## 2. Campaign Evidence Bundle Artifacts (`evidence/<campaign>/`)

- `campaign_config.json`: `CampaignConfig` (`bo.config.v1`), listing `suite_id`, `split`, `seeds`, `pass_k_values`, and authorized `subjects` with `pricing` schedules (or `None` when unknown).
- `suite_snapshot/`: Frozen copy of the suite at execution time so verifier re-execution does not depend on mutable external state.
- `executions.jsonl`: Append-safe line records of `ExecutionRecord`, each wrapping `CandidateSubmission` and signed `SamplingReceipt`.
- `verdicts.jsonl`: Signed `GradingVerdict` lines separating `status` (`pass`, `fail`, `refused`, `env_error`, `blocked`), `error_category`, `refusal_class`, `false_completion_detected`, orthogonal `TrackScores`, `MutationReport`, `CheatDetectionReport`, and optional `RubricScore`.
- `summary.json`: `CampaignSummary` containing unbiased `pass@k` with 95% confidence intervals, paired McNemar contrasts, `mean_mutation_score`, optional `human_calibration`, and `leakage_passed`.
- `leakage_report.json`: `LeakageReport` summarizing duplicates, near-duplicates, held-out leaks, and cutoff checks.
- `audit_chain.jsonl`: Tamper-evident hash chain of lifecycle events (`suite_loaded`, `campaign_completed`, `bundle_verified`, `rejudge`, `replay`).
- `checkpoint.json`: Atomic resume ledger of completed `(task_id, subject_id, seed)` keys.
- `reproducibility_manifest.json`: `ReproducibilityManifest` binding artifact SHA-256 digests, source revision SHA, Rust toolchain, `grader_revisions`, and `offline_reproducible`.
- `BUNDLE_SHA256SUMS.txt`: Optional sorted file checksum inventory checked by `bo-cli bundle-checksums --verify`.

## 3. Acceptance Gate Scorecard Schema

`bo-cli gates --bundle <dir>` and `/api/campaigns/{id}/gates` emit `AcceptanceGateReport` (`schema_version = "bo.gates.v1"`), evaluating `G01` through `G06` deterministically from persisted bundle files.
