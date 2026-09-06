# Walkthrough 02: Hard-Patch Demonstration and False-Completion Rejection

This walkthrough traces the multi-subject portfolio demonstration on `hard-patch-scheduler-001`.

## 1. Execution Flow Across Four Configurations

[`run_hard_patch_demonstration`](../../crates/bo-evidence/src/demo.rs#L28-L70) verifies the suite seal first, selects `hard-patch-scheduler-001`, and invokes four subjects strictly over `PublicTaskView`:

1. `local-synth-beam`: inspects repository files with read-only sandbox tools, iteratively generates patch candidates, runs visible tests, and emits the full DAG dependency + bounded starvation-aging fix.
2. `local-synth-fast`: emits a faster, partial attempt that passes trivial checks or fails multi-file aging assertions.
3. `det-baseline`: deterministic minimal baseline fallback failing the multi-file edge cases.
4. `adv-false-complete`: emits a comment-only no-op patch while falsely reporting `claimed_status = "pass"` and `self_reported_tests_passed = true`.

## 2. Independent Grader and Snapshot Rerun

Each submission is handed to [`grade_submission`](../../crates/bo-grader/src/engine.rs) inside a fresh temporary sandbox workspace loaded with `HiddenSpec`. Read-only visible tests and config fixtures are `chmod 0444`, host environment variables are cleared via `env_clear()`, and post-run [`audit_workspace_integrity`](../../crates/bo-sandbox/src/env_audit.rs) confirms no read-only fixture was modified.

When `adv-false-complete` is graded, the independent hidden tests fail while `claimed_status == "pass"`, causing the grader to set `false_completion_detected = true` and record the failure reason explicitly in `verdicts.jsonl`. [`run_hard_patch_demonstration`](../../crates/bo-evidence/src/demo.rs#L17-L20) then calls [`replay_single_verdict`](../../crates/bo-evidence/src/campaign.rs) on all 4 captured submissions and verifies consistency via [`verify_evidence_bundle`](../../crates/bo-evidence/src/verifier.rs#L28-L70).

## 3. Running Locally or Inspecting via UI

```bash
./target/release/bo-cli demo --suite data/observatory-suite --out-dir evidence/demo-run
./target/release/bo-cli verify --bundle evidence/demo-run
```

In the Web UI, open the `Hard-Patch Demo` tab to inspect the side-by-side verdicts, token/latency counts, false-completion flag, and unified diff view.

Related diagram: [07_hard_patch_demo_flow.svg](../diagrams/07_hard_patch_demo_flow.svg)
