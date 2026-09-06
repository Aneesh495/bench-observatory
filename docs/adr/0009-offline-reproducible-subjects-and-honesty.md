# ADR 0009: Offline-Reproducible Local Subjects Paired with Loopback-Tested HTTP/CLI Adapters

- Status: Accepted
- Date: 2026-06-24

## Context

Continuous integration pipelines, third-party auditors, and air-gapped environments cannot depend on paid external cloud API credentials or non-deterministic remote model endpoints to verify harness correctness. Conversely, testing HTTP transports only against mocked Rust trait objects misses HTTP serialization and socket-lifecycle bugs.

## Decision

Bench Observatory executes offline acceptance campaigns strictly using deterministic offline-reproducible local solver configurations (`local-synth-beam`, `local-retrieval-pro`, `local-synth-fast`, `deterministic-baseline`) and explicit `AdversarialFalseComplete` probes, all operating strictly over `PublicTaskView` and sandboxed `RepoToolExecutor`. External transports (`OpenAiCompat`, `AnthropicCompat`, `GeminiCompat`, `SubprocessCli`) carry explicit `authorized` flags, `SamplingCache` keys separating model versions and seeds, and end-to-end unit tests against a real loopback `TcpListener`. Whenever pricing is absent, cost is reported explicitly as `None` / `"unknown"`.

## Consequences

- Anyone cloning the repository can reproduce complete multi-subject held-out campaigns offline without API keys.
- Offline acceptance scores measure local heuristic synthesis vs baseline architectures, never impersonating third-party frontier model scores.
