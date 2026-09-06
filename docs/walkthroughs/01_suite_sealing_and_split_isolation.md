# Walkthrough 01: Sealing the Task Suite and Enforcing Split Isolation

This walkthrough traces how Bench Observatory authors, validates, hashes, and cryptographically freezes benchmark splits before any model or baseline executes.

## 1. Suite Generation and Disjoint Splits

All built-in tasks are assembled deterministically in [`bootstrap_observatory_suite`](../../crates/bo-tasks/src/lib.rs) across separate domain modules:

- Code creation (`code_gen.rs`, `code_extra_gen.rs`, `code_systems_gen.rs`, `code_concurrency_gen.rs`, `code_compiler_gen.rs`, `code_network_gen.rs`, `code_storage_gen.rs`, `rust_bash_gen.rs`)
- Multi-file repository patching (`patch_gen.rs`, `patch_extra_gen.rs`, `patch_systems_gen.rs`, `patch_txn_gen.rs`, `patch_state_gen.rs`, `patch_network_gen.rs`, `patch_storage_gen.rs`)
- Structured JSON extraction (`structured_gen.rs`, `structured_extra_gen.rs`, `structured_openapi_gen.rs`, `structured_sarif_gen.rs`, `structured_policy_gen.rs`)
- Grounded source retrieval and calibrated refusals (`retrieval_gen.rs`, `retrieval_extra_gen.rs`, `retrieval_advisory_gen.rs`, `retrieval_policy_gen.rs`)
- Long-context needle and dependency extraction (`long_context_gen.rs`, `long_context_extra_gen.rs`, `long_context_code_gen.rs`, `long_context_ir_gen.rs`, `long_context_audit_gen.rs`)

Development smoke blueprints (`TaskSplit::Dev`) and held-out blueprints (`TaskSplit::HeldOut`) use disjoint slugs and `paired_group_id` prefixes so parameter sweeps cannot cross split boundaries.

## 2. Canonical Hashing and Float Quantization

Because serde floating-point serialization can drift by 1 ULP across JSONL roundtrips, [`canonicalize_json_value`](../../crates/bo-domain/src/hashing.rs#L24-L54) recursively sorts object keys and quantizes finite non-integer numbers to `f9:{scaled}` strings at `1e-9` resolution prior to SHA-256 and HMAC-SHA256 signing.

## 3. Binary Merkle Root and Suite Seal

[`TaskCatalog::seal_suite`](../../crates/bo-tasks/src/catalog.rs) records each task's `bundle_hash`, builds a deterministic binary SHA-256 Merkle tree (verified by [`merkle_root_hex`](../../crates/bo-domain/src/hashing.rs) and [`build_merkle_inclusion_proof`](../../crates/bo-domain/src/provenance.rs#L28-L62)), binds `dev_tasks` and `held_out_tasks` counts, and signs `SealedSuiteManifest`. [`validate_suite_freeze_policy`](../../crates/bo-domain/src/split_policy.rs#L31-L108) rejects any campaign run lacking a valid seal, containing uncleared rights, violating the contamination cutoff timestamp, or sharing paired groups across splits.

## 4. Verification Step

```bash
./target/release/bo-cli bootstrap --out-dir data/observatory-suite
./target/release/bo-cli leakage-audit --suite data/observatory-suite
./target/release/bo-cli containment-scan --suite data/observatory-suite
```

Related diagram: [05_seal_and_provenance.svg](../diagrams/05_seal_and_provenance.svg)
