# ADR 0011: Hash-Chained Campaign Audit Trail Alongside Atomic Checkpoint Recovery

- Status: Accepted
- Date: 2026-06-24

## Context

Long multi-seed campaigns across hundreds of coding tasks and sandbox runs may be interrupted by signal termination or disk power loss mid-write, leaving trailing half-written lines in JSONL logs or stale progress checkpoints.

## Decision

Campaigns persist progress incrementally via temp-file + atomic rename (`checkpoint.json`), emit cryptographically chained events (`AuditChain` linking `seq`, `prev_hash`, `entry_hash`, and HMAC signature) in `audit_chain.jsonl`, and ship `audit_and_recover_bundle()` (`bo-cli recover --apply`) to strip partial malformed trailing JSONL lines and reconcile checkpoint keys with verified verdicts. Final bundles also generate `BUNDLE_SHA256SUMS.txt`.

## Consequences

- Interrupted runs resume cleanly without duplicating executions or corrupting intact prior records.
- Any post-hoc modification or deletion of middle audit events breaks hash-chain verification.
