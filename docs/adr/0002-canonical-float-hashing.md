# ADR 0002: Canonical JSON Value Serialization with Fixed-Precision Float Quantization

- Status: Accepted
- Date: 2026-06-24

## Context

HMAC-SHA256 signatures over structured telemetry structs (`SamplingReceipt`, `GradingVerdict`, `SealedSuiteManifest`) failed intermittently when persisted via newline-delimited JSON (`verdicts.jsonl`, `executions.jsonl`) and reloaded for independent verification. IEEE-754 floating-point roundtrips (`f64` fields such as `cost_usd`, `temperature`, `partial_credit`) occasionally shifted by 1 ULP across decimal formatting and parsing.

## Decision

`bo_domain::hashing::canonicalize_json_value` recursively sorts every JSON object map key lexicographically and formats every finite non-integer JSON number into a deterministic fixed-scale string `"f9:{scaled}"` quantized at `1e-9` before computing canonical SHA-256 digests or HMAC signatures.

## Consequences

- Signatures verified after JSONL disk serialization and deserialization remain bit-exact across platforms and Rust standard library updates.
- Any floating-point change smaller than `0.5e-9` inside signed structs is normalized rather than hashed distinctly, which is well below cost and score significance thresholds.
