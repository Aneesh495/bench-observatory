# ADR 0008: Multi-Layer Leakage, Clone, and Containment Detection Across Splits

- Status: Accepted
- Date: 2026-06-24

## Context

Benchmark contamination takes multiple forms: exact prompt copies, template clones where variable identifiers are renamed, shared parametric templates spanning `dev` and `held_out` splits, or training-cutoff violations where source documents postdate an evaluation boundary.

## Decision

`bo-leakage` combines four orthogonal detectors: (1) normalized 5-shingle Jaccard with 32-band 128-hash MinHash LSH indexing, (2) alpha-normalized AST identifier renaming (`alpha_ast`) to detect renamed code solutions across subjects or reference corpora, (3) inverted 5-gram containment scoring emitting exact overlapping evidence token spans, and (4) strict `paired_group_id` split separation and `created_utc <= cutoff_utc` policy checks. Every template generator assigns unique task headers, cohorts, and disjoint `dev`/`held_out` blueprints.

## Consequences

- Leakage audits run in sub-second time locally and gate acceptance and release verification.
- Template authors cannot reuse a blueprint slug across `dev` and `held_out` without failing split-freeze checks.
