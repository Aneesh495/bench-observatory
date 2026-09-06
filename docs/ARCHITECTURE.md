# Bench Observatory Architecture Overview

Bench Observatory isolates benchmark authoring, task inference, sandboxed code execution, grading, statistical reporting, and cryptographic integrity auditing into separate crate boundaries.

![System Architecture](diagrams/01_system_architecture.svg)

## Workspace Crates

| Crate | Responsibility | Isolation Guarantee |
| :--- | :--- | :--- |
| `bo-domain` | Schemas, canonical JSON/float hashing, Merkle proofs, HMAC receipts, split policy | Zero IO or network side effects |
| `bo-sandbox` | RAII `TempDir`, `env_clear()`, `setpgid`, `rlimit`, OCI export, seccomp/SBPL profiles | Strips host env credentials before child spawn |
| `bo-tasks` | Suite bootstrapping, JSONL importer, cryptographic Merkle sealing (`SealedSuiteManifest`) | Separates `PublicTaskView` from `HiddenSpec` |
| `bo-leakage` | 5-shingle Jaccard, 32-band MinHash LSH, alpha-AST clones, 5-gram containment | Flags `dev`/`held_out` leaks and cutoff breaches |
| `bo-adapters` | OpenAI, Anthropic, Gemini, Subprocess CLI, and offline-reproducible local subjects | Receives `PublicTaskView` only; never sees hidden tests |
| `bo-grader` | Hidden test execution, JSON Schema checks, retrieval/refusal grading, mutants, cheat checks | Grades strictly from frozen `HiddenSpec` + clean sandbox |
| `bo-stats` | Unbiased `pass@k`, Wilson/bootstrap CIs, McNemar + BH-FDR, 2PL IRT, ANOVA ICC, SPRT | Deterministic ChaCha8 sampling, separates task vs seed variance |
| `bo-evidence` | Campaign runner, checkpoint recovery, audit chain, 8-check verifier, 6 negative controls, G01-G06 gates | Recomputes stats and re-executes decisive samples |
| `bo-server` | Axum HTTP API, Prometheus `/metrics`, SPA static serving | Typed error envelopes, read-only/bounded mutations |
| `bo-cli` | Entry point (`bootstrap`, `demo`, `acceptance`, `verify`, `neg-controls`, `gates`, `serve`, `release`) | JSON & ASCII `--table` outputs |

## Portfolio Boundaries

Bench Observatory complements adjacent evaluation and workflow projects without duplicating their focus:

- Unlike single-session agent telemetry tracers or eval dashboards tied to one provider runtime, Bench Observatory enforces independent cryptographic sealing of task splits prior to model execution, sandboxed multi-language verification across Python/Node.js/Rust/POSIX Shell, semantic negative controls that reject falsified grader revisions or receipts even when ordinary file hashes are recomputed, and paired statistical power analysis across models and seeds.
- Related architecture decisions are indexed under [`docs/adr/`](adr/0001-modular-crate-isolation.md).
