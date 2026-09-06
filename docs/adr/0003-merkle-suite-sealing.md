# ADR 0003: Pre-Evaluation Merkle Sealing of Task Splits and Prompts

- Status: Accepted
- Date: 2026-06-24

## Context

Post-hoc editing of prompts, hidden assertions, or `dev` vs `held_out` split memberships invalidates historical benchmark comparisons and conceals leakage. Relying solely on Git history does not bind runtime execution bundles to exact task definitions.

## Decision

Before running campaigns against a task suite, `TaskCatalog::seal_suite` computes per-task canonical hashes (`input_hash`, `hidden_hash`, `oracle_hash`, `grader_hash`, `bundle_hash`), constructs a binary SHA-256 Merkle root (`merkle_root_hex`), binds dev/held-out split counts, and emits an HMAC-signed `SealedSuiteManifest`. Every `GradingVerdict` records `task_bundle_hash` and `ReproducibilityManifest` records `suite_merkle_root`.

## Consequences

- Silent edits to hidden tests, prompts, or split assignments are caught immediately by independent `verify_evidence_bundle` checks.
- Adding new tasks requires explicitly creating a new suite seal version.
