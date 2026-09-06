# Bench Observatory

Bench Observatory is a reproducible benchmark platform, isolated execution sandbox, independent grading harness, and web dashboard built to detect silent failures, grading loopholes, leakage, and statistical fragility in LLM and coding-agent evaluations.

![System Architecture](docs/diagrams/01_system_architecture.svg)

## Why It Exists

Standard coding benchmarks often trust model-supplied exit status, evaluate small single-seed prompts without uncertainty bounds, reuse public tasks vulnerable to training contamination, or fail to verify whether reported scores match underlying sandbox logs. Bench Observatory treats every benchmark claim as untrusted until proven by cryptographic hashes, independent test execution, mutation checks, leakage audits, and negative controls.

## Key Capabilities

- **Multi-domain cryptographically sealed benchmark suite**: `902` rights-cleared synthetic tasks (`24` dev, `878` held-out, including `246` held-out `repo_patch` tasks) across `code_creation`, `repo_patch`, `structured_output`, `source_retrieval`, and `long_context` in Python, Node.js, JSON, plain text, Rust, and Bash, frozen under a SHA-256 Merkle tree before evaluation.
- **Orthogonal sandboxed grading & adversarial verification**: Independent verification executes hidden tests in clean temporary workspaces with `env_clear()`, strict timeouts via process-group termination, truncated stdout/stderr bounds, path/hidden-file isolation, known-wrong payload rejection (`known_wrong_all_rejected=true`), and automated mutation scoring (`mean_mutation_score=0.825`).
- **Paired statistics & multi-seed stability diagnostics**: Evaluates paired subjects across multiple seeds reporting unbiased pass@k (`k=1,2,3`), bootstrap and Wilson 95% confidence intervals, paired McNemar chi-square tests with Benjamini-Hochberg FDR adjustment, minimum detectable effect sizes (80% power), random-effects ANOVA ICC flakiness decomposition, IRT item discrimination/difficulty, Expected Calibration Error (ECE), refusal precision/recall/F1, and false-completion counts.
- **Tamper-evident provenance & semantic negative controls**: Emits HMAC-signed reproducibility manifests, per-execution sampling receipts linking token counts directly to adapters, append-only hash-chained audit logs (`audit_chain.jsonl`), an 8-check independent verifier (`bo-cli verify`), and 6 automated semantic negative controls (`bo-cli neg-controls`) that recompute ordinary file digests after tampering to verify that verifier checks catch semantic fraud.
- **CLI & Web Observatory**: Single Rust workspace binary (`bo-cli`) and React/TypeScript Web UI (`bo-cli serve`) serving live campaign scoreboards, gate scorecards (`G01` through `G06`), domain breakdowns, failure inspection, replay, re-judge, and standalone HTML/CSV/Markdown exports.

## Verified Acceptance Gates (`G01` - `G06`)

Running `./target/release/bo-cli acceptance` on `observatory-v1` (Merkle root `4310e9c9e0a9555109ec184aec6ad8aba313dfc9d0c4f5b318a316b88c58b187`) passed `6/6` gates (`all_gates_passed=true`):

| Gate | Requirement | Observed Measurement | Status |
| --- | --- | --- | --- |
| **G01** | `held_out >= 200`, `repo_patch >= 24`, Merkle `sealed=true` | `held_out=878`, `held_patches=246`, `sealed=true` | PASS |
| **G02** | `subjects >= 3`, pass@k, CIs, variance, tokens, cost, errors | `subjects=4`, `seeds=3`, `paired_comparisons=6` | PASS |
| **G03** | `mutation_score >= 0.50`, `known_wrong_rejected=true`, `kappa > 0.50` | `mean_mutation_score=0.825`, `known_wrong_all_rejected=true`, `kappa=0.824` | PASS |
| **G04** | Offline reproducible run, pinned revisions, replayable snapshots | `offline=true`, `grader_revs=24` | PASS |
| **G05** | Zero leaks, inert sandbox probes, verifier, `>= 4` negative controls | `leakage=true`, `verify=true`, `neg_controls=true` (`6/6`), `sandbox_probes=true` (`5/5`) | PASS |
| **G06** | Working UI/CLI workflows and provenance strictly from executed runs | `executed_subjects=4`, `total_executions=10536` | PASS |

## Observed Results Snapshot

### Held-Out Campaign (`acceptance-held-out-v1`, 878 tasks x 4 subjects x 3 seeds)

| Subject | Pass Rate | pass@1 [95% CI] | pass@3 | Mean Cost | Mean Wall | False Completions | Strongest / Weakest Domains |
| --- | ---: | --- | ---: | ---: | ---: | ---: | --- |
| `local-synth-beam` | 94.38% (2486/2634) | 0.944 [0.930, 0.957] | 0.970 | $1.7983 | 57.0 ms | 23 | `code_creation` 100.0%, `source_retrieval` 75.6% |
| `local-synth-fast` | 65.68% (1730/2634) | 0.657 [0.637, 0.676] | 0.938 | $0.5705 | 57.5 ms | 146 | `code_creation` 77.6%, `source_retrieval` 51.3% |
| `local-retrieval-pro` | 56.26% (1482/2634) | 0.563 [0.533, 0.591] | 0.666 | $1.0356 | 60.6 ms | 380 | `long_context` 98.8%, `repo_patch` 0.0% |
| `det-baseline` | 0.68% (18/2634) | 0.007 [0.002, 0.013] | 0.007 | $0.0000 | 30.4 ms | 0 | `code_creation` 2.3%, 4 other domains 0.0% |

### Hard-Patch Demo (`hard-patch-demo-v1` on `hard-patch-scheduler-001`)

- `local-synth-beam`: `1/1` passed (`59 ms`, `false_completion_count=0`).
- `local-synth-fast`: `1/1` passed (`52 ms`, `false_completion_count=0`).
- `det-baseline`: `0/1` passed (`39 ms`, runtime test failure, `false_completion_count=0`).
- `adv-false-complete`: `0/1` passed (`39 ms`, `false_completion_count=1`; detected subject claiming completion while failing independent hidden assertions).

## Quickstart

### Prerequisites

- Rust (`stable` toolchain via `rustup`, locked dependencies in `Cargo.lock`)
- Python 3 (`python3` in PATH for Python task execution, diagram rendering, and doc linting)
- Node.js & npm (for `node_js` task sandboxing and building `web/dist`)
- Graphviz `dot` (optional, required only to re-render `.dot` diagrams)

### Build, Verify, and Launch

```bash
# Build frontend assets and Rust release binary
cd web && npm ci && npm run typecheck && npm run build && cd ..
cargo build --workspace --release

# Bootstrap and cryptographically seal the 902-task suite
./target/release/bo-cli bootstrap --out-dir data/observatory-suite

# Verify every oracle solution in clean sandboxes (902/902)
./target/release/bo-cli verify-oracle --suite data/observatory-suite

# Run the hard-patch demo and independently verify the bundle (8/8 checks)
./target/release/bo-cli demo --suite data/observatory-suite --out-dir evidence/first-demo
./target/release/bo-cli verify --bundle evidence/first-demo --out evidence/first-demo/verification_report.json

# Run the full held-out campaign, verification, 6 negative controls, and gate evaluation
./target/release/bo-cli acceptance --suite data/observatory-suite --out-dir evidence/acceptance
./target/release/bo-cli verify --bundle evidence/acceptance --out evidence/acceptance/verification_report.json
./target/release/bo-cli neg-controls --bundle evidence/acceptance --out evidence/acceptance/negative_controls.json
./target/release/bo-cli gates --bundle evidence/acceptance --table

# Launch the Web Observatory (API + React frontend at http://127.0.0.1:8792)
./target/release/bo-cli serve --suite data/observatory-suite --evidence evidence --port 8792
```

Live API smoke checks when `bo-cli serve` is running:

```bash
curl -s http://127.0.0.1:8792/api/health
curl -s http://127.0.0.1:8792/api/campaigns
curl -s http://127.0.0.1:8792/api/campaigns/acceptance/gates
```

## Workspace Layout

- `crates/bo-domain`: Core schemas, canonical float/JSON hashing, HMAC manifests, Merkle suite sealing, and capability normalization.
- `crates/bo-tasks`: Parameterized task suite generators across 5 domains and 6 runtimes plus oracle verification inputs.
- `crates/bo-sandbox`: Process-isolated execution sandbox (`env_clear`, timeout killpg, output bounds, diff application, static checks, inert security probes, and OCI/seccomp/SBPL profile exporters).
- `crates/bo-adapters`: Subject adapters (offline reference subjects plus OpenAI-compatible HTTP client with SSE streaming, pricing/unknown cost preservation, backoff, and tool protocol dialect normalization).
- `crates/bo-grader`: Independent verifier, partial credit and AST/diff edit-quality rubric scorer, mutation coverage analyzer, and human-panel calibration metrics.
- `crates/bo-stats`: Pass@k, Wilson and bootstrap CIs, paired McNemar/FDR power analysis, random-effects ANOVA ICC decomposition, IRT, Pareto frontier, and calibration ECE.
- `crates/bo-leakage`: Exact deduplication, MinHash LSH near-duplicate detection, AST alpha-renamed overlap, 5-gram containment scanning, and knowledge-cutoff auditing.
- `crates/bo-evidence`: Campaign runner, 8-check independent verifier, 6 semantic negative controls, hash-chained audit logs, crash recovery, acceptance gates `G01`..`G06`, and HTML/Markdown/checksum exports.
- `crates/bo-server`: `axum` REST and Prometheus metrics server hosting the Web Observatory SPA.
- `crates/bo-cli`: Operator CLI exposing 31 subcommands for suite authoring, execution, replay, re-judging, auditing, diagnostics, and releases.
- `web/`: React 19 + TypeScript + Vite Web Observatory dashboard.

## Scope & Honest Limitations

- Offline subjects (`local-synth-beam`, `local-synth-fast`, `local-retrieval-pro`, `det-baseline`, `adv-false-complete`) run deterministically without network access so every bundle is byte-reproducible. External HTTP model adapters (`OpenAI`, `Anthropic`, local servers) are implemented behind strict secret scrubbing and network opt-in, and no external commercial endpoints were scored offline.
- Template generators introduce within-split near-duplicates (`1158` warnings) and shared instructional framing (`170` cross-split 5-gram containment matches at `>= 0.65`) while holding `held_out_leaks=0`.
- Host process sandboxing provides defense-in-depth on developer machines; Linux container/seccomp-BPF profiles generated by `bo-cli oci-export` are recommended for adversarial multi-tenant grading. See [Limitations](docs/LIMITATIONS.md) for the complete technical register.

## Documentation

- [Architecture Overview](docs/ARCHITECTURE.md)
- [Data Contracts & Schemas](docs/DATA_CONTRACTS.md)
- [Suite & Split Design](docs/DATA.md)
- [Performance & Evaluation Measurements](docs/PERFORMANCE.md)
- [Operator Runbook](docs/RUNBOOK.md)
- [Operations & CI/CD](docs/OPERATIONS.md)
- [Security & Sandbox Model](docs/SECURITY_SANDBOX.md)
- [Known Limitations](docs/LIMITATIONS.md)
- [Architecture Decision Records (14 ADRs)](docs/adr/0001-modular-crate-isolation.md)
- [System Diagrams (14 DOT / SVG / PNG)](docs/diagrams/01_system_architecture.svg)
- Walkthroughs:
  - [01: Suite Sealing & Split Isolation](docs/walkthroughs/01_suite_sealing_and_split_isolation.md)
  - [02: Hard-Patch Demo & False-Completion Detection](docs/walkthroughs/02_hard_patch_demo_and_false_completion.md)
  - [03: Semantic Negative Controls & Independent Verifier](docs/walkthroughs/03_semantic_negative_controls_and_verifier.md)
  - [04: Rejudge, Replay, Recovery & Statistics](docs/walkthroughs/04_rejudge_replay_recovery_and_stats.md)

## License

Dual-licensed under Apache-2.0 and MIT terms. See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) for third-party dependency attributions.
