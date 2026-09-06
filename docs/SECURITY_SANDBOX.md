# Security Model and Sandbox Containment

![Sandbox Isolation](diagrams/02_sandbox_isolation.svg)
![OCI and Seccomp Boundary](diagrams/13_oci_seccomp_sbpl_boundary.svg)

## Defense Layers

1. **Pre-Submission View Separation (`PublicTaskView`)**: Inference adapters never receive `HiddenSpec` assertions or oracle implementations. Hidden tests are materialized inside the temporary workspace only after the candidate submission has been captured and hashed.
2. **Workspace Isolation (`bo-sandbox/src/workspace.rs`)**: Every execution allocates a fresh RAII `tempfile::TempDir`, rejects path traversal (`..`, absolute paths, Windows separators) via `validate_relative_repo_path`, rejects symlinks pointing outside the sandbox root, and marks `visible_tests` and read-only config files `chmod 0444`.
3. **Environment Scrubbing & Process Group Control (`bo-sandbox/src/runner.rs`)**: Subprocesses spawn via `Command::env_clear()` with controlled `PATH`, workspace-scoped `HOME`/`TMPDIR`, POSIX `setpgid(0, 0)`, CPU/address-space `rlimit` bounds, output truncation ceilings (`max_stdout_bytes`, `max_stderr_bytes`), and watchdog timeout termination across the full process group (`killpg`).
4. **Rust Toolchain Resolution Under `env_clear()`**: `rust_bash_runner.rs` resolves the real `rustc` binary path via `rustup which rustc` outside the scrubbed environment so compiled Rust tasks execute cleanly with zero host environment leakage.
5. **Static Cheat & Exfiltration Scanner (`static_guard.rs`)**: Scans candidate Python/Node.js/Rust/shell code for blocked imports and evasion patterns (`socket`, `urllib`, `requests`, `http.client`, `subprocess`, `sys.exit(0)`, `std::net::TcpStream`, `std::process::Command`).
6. **Post-Run Read-Only Integrity Verification (`env_audit.rs`)**: Compares SHA-256 digests of all read-only visible tests and read-only starter files after child exit to catch attempts to relax assertions or overwrite fixtures.
7. **OCI, Seccomp-BPF, and macOS Seatbelt Profile Generation**: `bo-cli oci-export` and `seccomp_profile.rs` generate compliant OCI `config.json` bundles, Linux `SCMP_ACT_ERRNO` syscall allowlists excluding `socket`/`connect`/`sendto`/`ptrace`/`mount`, and macOS Seatbelt `(deny default)` + `(deny network*)` profiles.

## Inert Security Verification (`sandbox-probes`)

`bo_sandbox::fixtures::run_inert_security_probes()` validates five concrete containment behaviors on every test run and acceptance campaign without launching destructive host operations:

1. Env secret scrubbing (canary host secret env var is absent inside child subprocess).
2. Read-only file preservation / post-run workspace audit.
3. Disallowed network import rejection by `static_guard`.
4. Path traversal (`../../etc/passwd`) rejection during workspace materialization.
5. Wall-clock timeout enforcement terminating infinite sleep loops cleanly via `killpg`.
