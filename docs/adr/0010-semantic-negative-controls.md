# ADR 0010: Six Semantic Negative Controls That Recompute Ordinary Hashes

- Status: Accepted
- Date: 2026-06-24

## Context

Trivial integrity checks that only hash raw JSON strings pass even if someone falsifies verdicts, corrupts a sampling receipt, swaps an unauthorized grader revision, and recomputes file-level SHA-256 checksums afterward.

## Decision

`bo_evidence::neg_controls` implements 6 automated semantic negative controls (`run_semantic_negative_controls`) that clone a valid evidence bundle into isolated temporary directories, inject deliberate semantic corruptions (verdict status flip + summary recomputation, receipt hash tampering, inflated summary pass rate, held-out leak into dev, broken middle entry in `AuditChain`, swapped grader revision) while recomputing ordinary artifact SHA-256 checksums, and require `verify_evidence_bundle` to reject all 6 controls.

## Consequences

- Regression tests verify that semantic tamper checks cannot be defeated by merely updating `manifest.json` file checksums.
- Verification remains strict against post-hoc data doctoring.
