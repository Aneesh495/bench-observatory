# ADR 0007: False-Completion Detection and Dual-Layer Cheat Prevention

- Status: Accepted
- Date: 2026-06-24

## Context

Coding agents and evaluation wrappers frequently report "all tests passed" after editing read-only tests, running only smoke checks, catching `Exception` broadly around `sys.exit(0)`, or introducing network exfiltration calls. Notice specifically in Python that `sys.exit(0)` raises `SystemExit` (which inherits from `BaseException`, bypassing `except ValueError`), causing naive error-handling harnesses to exit cleanly with status 0.

## Decision

`bo-grader` combines dynamic execution of hidden test suites against mutated/known-wrong solutions with static security/cheat scanning (`bo_sandbox::static_guard` and `bo_grader::mutation`) and explicitly marks `false_completion_detected = true` whenever a candidate sets `claimed_status = "pass"` or `self_reported_tests_passed = true` while failing independent hidden checks or post-run read-only workspace integrity verification.

## Consequences

- Adversarial false completions (including no-op edits with passing self-reports) are flagged explicitly in summaries, stability matrices, and the Hard-Patch UI view.
- Known disallowed APIs (`subprocess`, `socket`, `ctypes`, `sys.exit(0)`) are rejected even if hidden runtime tests accidentally tolerate them.
