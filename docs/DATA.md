# Benchmark Suite Composition, Provenance, and Split Policy

All 902 tasks in the default `observatory-v1` suite are deterministically synthesized, rights-cleared (`rights_cleared: true`, MIT / CC0-1.0), and cryptographically sealed prior to model observation (`sealed_manifest.json`).

![Leakage and Split Purity](diagrams/06_leakage_and_split_purity.svg)

## 1. Exact Domain and Split Distribution (`observatory-v1`)

| Domain | `dev` Split | `held_out` Split | Total Tasks | Pass Definition |
| :--- | ---: | ---: | ---: | :--- |
| `code_creation` | 7 | 256 | 263 | `all_hidden_tests_pass` |
| `repo_patch` | 5 | 246 | 251 | `patch_applies_and_hidden_tests_pass` |
| `structured_output` | 4 | 136 | 140 | `json_schema_exact_match` |
| `source_retrieval` | 4 | 104 | 108 | `grounded_citations_and_facts` or `refusal_required_on_insufficient_evidence` |
| `long_context` | 4 | 136 | 140 | `json_schema_exact_match` |
| **Total** | **24** | **878** | **902** | Merkle sealed before execution |

## 2. Runtime and Payload Breakdown

- `python`: 319 executable tasks
- `json`: 280 schema-enforced extraction tasks
- `node_js`: 163 executable tasks
- `plain_text`: 108 grounded retrieval and calibrated refusal tasks
- `rust`: 25 compiled native Rust tasks
- `bash`: 7 POSIX shell (`sh`) tasks

## 3. Rights Clearance and Attribution

Every task records `provenance.author`, `provenance.license` (`MIT` or `CC0-1.0`), `provenance.created_utc`, `provenance.rights_cleared`, and a split-isolated `provenance.paired_group_id`. Development smoke blueprints (`dev`) and sealed evaluation blueprints (`held_out`) share zero `paired_group_id` values and zero exact prompt hashes (`held_out_leaks = 0`, `exact_duplicates = 0`, `cutoff_violations = 0`).

## 4. Oracle & Adversarial Coverage

Every executable task bundles both:
1. A verified reference `OracleSpec` solution (`bo-cli verify-oracle` verified `902 / 902` tasks passing cleanly inside isolated sandboxes).
2. Explicit `AdversarialCase` payloads (`known_wrong`, `vacuous_schema`, `stale_advisory_hallucination`, `context_truncation`) evaluated by `bo-grader` to confirm non-vacuous test discrimination.

For long-running campaigns or custom external benchmarks imported via `bo-cli ingest`, raw source datasets remain excluded from release binaries unless explicitly rights-cleared and hashed in `sealed_manifest.json`.
