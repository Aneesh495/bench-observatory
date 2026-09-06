# ADR 0013: Declarative OCI Bundles, Linux Seccomp Allowlists, and macOS Seatbelt Profiles

- Status: Accepted
- Date: 2026-06-24

## Context

Evaluators deploy Bench Observatory across heterogeneous developer workstations (macOS Apple Silicon without Docker) and headless Linux CI runners where OCI `runc` or `crun` may optionally be available. Hard-coding Docker CLI calls breaks portability where daemons are unavailable or disallowed.

## Decision

`bo-sandbox` enforces strict process-level containment natively across POSIX hosts (`env_clear()`, `setpgid`, `rlimit`, read-only permissions, path/symlink escape rejection) while also generating OCI Runtime Specification bundles (`config.json`, read-only bind mounts), Linux `seccomp-bpf` (`SCMP_ACT_ERRNO` default blocking `socket`/`connect`/`ptrace`/`mount`), and macOS Seatbelt (`(deny default)` + `(deny network*)`) profiles inspectable via `bo-cli oci-export` and the Web UI OCI tab.

## Consequences

- Sandbox isolation probes execute cleanly without requiring a running Docker daemon.
- Operators running Linux `runc`/`crun` containers can consume exported `config.json` and seccomp profiles directly, while local subprocess mode on non-containerized hosts has explicitly documented kernel-namespace boundaries in [LIMITATIONS.md](../LIMITATIONS.md).
