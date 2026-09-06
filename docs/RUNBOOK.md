# Operational Runbook and Release Pipeline

This runbook documents repeatable local setup, full verification commands, bundle diagnostics, crash recovery, and release staging.

## 1. Prerequisites

- Rust 1.88.0+ (`rustc`, `cargo`, `rustup` with active toolchain)
- Node.js 22+ and `npm`
- Python 3.10+ (used for diagram rendering, docs linter, and Python sandboxed tasks)
- Graphviz (`dot` executable) for regenerating `.svg` and `.png` diagrams

## 2. Standard Execution Flow

```bash
# 1. Build Web UI assets and Release Rust binaries
make web-build
make build

# 2. Generate and cryptographically seal the 902-task suite
./target/release/bo-cli bootstrap --out-dir data/observatory-suite

# 3. Verify reference oracle solutions inside clean sandboxes
./target/release/bo-cli verify-oracle --suite data/observatory-suite

# 4. Run hard-patch demonstration and independently verify
./target/release/bo-cli demo --suite data/observatory-suite --out-dir evidence/demo
./target/release/bo-cli verify --bundle evidence/demo

# 5. Run held-out acceptance campaign across authorized configs and 3 seeds
./target/release/bo-cli acceptance --suite data/observatory-suite --out-dir evidence/acceptance
./target/release/bo-cli verify --bundle evidence/acceptance
./target/release/bo-cli neg-controls --bundle evidence/acceptance
./target/release/bo-cli gates --bundle evidence/acceptance --table
```

## 3. Inspection and Diagnostics

```bash
# Re-score formatting/clarity rubric without re-sampling candidate models
./target/release/bo-cli rejudge --bundle evidence/acceptance --judge-id rubric-v2

# Re-execute one specific sample in a fresh sandbox
./target/release/bo-cli replay --bundle evidence/acceptance \
  --task-id hard-patch-scheduler-001 --subject-id local-synth-beam --seed 101

# Inspect longitudinal portfolio matrix, variance ANOVA, and task stability
./target/release/bo-cli portfolio-matrix --evidence-root evidence --table
./target/release/bo-cli variance-anova --bundle evidence/acceptance
./target/release/bo-cli stability-matrix --bundle evidence/acceptance

# Serve interactive Observatory UI at http://127.0.0.1:8792
./target/release/bo-cli serve --suite data/observatory-suite --evidence evidence --port 8792
```

## 4. Failure Triage and Recovery

![Crash Recovery](diagrams/11_crash_recovery_lifecycle.svg)

- **Interrupted JSONL tail**: If a process is terminated mid-write leaving a truncated line in `executions.jsonl` or `verdicts.jsonl`, run `./target/release/bo-cli recover --bundle <dir> --apply` to quarantine partial lines and resynchronize `checkpoint.json` with verified verdicts before resuming.
- **Unauthorized External Subject Rejected**: `config.validate()` fails immediately if an external subject sets `authorized: false` or specifies incompatible schema versions. Never supply real production API credentials inside automated CI jobs; test external HTTP adapters only against loopback endpoints or controlled developer sandboxes.
- **Disk Footprint Budget**: Keep total local workspace and `target/` size bounded under 5 GB. Remove temporary `evidence/` or `dist_pkg/` runs or run `cargo clean` when reclaiming build artifacts.
