# ADR 0004: Clean-Environment Subprocess Sandbox with Explicit Toolchain Binary Resolution

- Status: Accepted
- Date: 2026-06-24

## Context

Executing untrusted model-generated code must strip host credentials (`env_clear()`) so candidate code cannot exfiltrate API keys or host variables. However, on hosts using `rustup`, invoking `rustc` after `env_clear()` fails because the `rustup` proxy depends on `RUSTUP_HOME`, `CARGO_HOME`, or `HOME` pointing to user directories.

## Decision

All candidate and test executions run in fresh `tempfile::TempDir` workspaces using `Command::env_clear()`, explicit `HOME`/`TMPDIR` pinned to the isolated workspace, `setpgid(0, 0)` process-group creation, `rlimit` CPU/memory bounds, read-only `chmod 0444` on visible tests and immutable config files, and process-group `SIGKILL` on timeout. For Rust tasks (`bo_sandbox::rust_bash_runner`), the host resolves the real compiler binary via `rustup which rustc` outside the child environment and executes that resolved compiler binary directly inside the cleared sandbox.

## Consequences

- Candidate Rust, Python, Node.js, and POSIX shell code runs with zero ambient host credentials while compiling deterministically across macOS and Linux.
- Without Docker/Podman rootless containers, process-level filesystem containment relies on host permissions, symlink traversal checks, static import guards, and documented macOS SBPL / Linux seccomp profiles rather than kernel namespaces.
