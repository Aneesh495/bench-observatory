use std::process::Command;

use bo_domain::{BoResult, ErrorCategory, ResourcePolicy, SandboxOutcome};

use crate::runner::execute_in_sandbox;
use crate::workspace::SandboxWorkspace;

fn resolve_rustc_binary() -> String {
    if let Ok(out) = Command::new("rustup").args(["which", "rustc"]).output()
        && out.status.success()
    {
        let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !p.is_empty() {
            return p;
        }
    }
    "rustc".to_string()
}

/// Compiles a standalone Rust source/test file inside the isolated sandbox with
/// `rustc --edition 2021` and executes the resulting binary under `policy`.
/// Compilation failures are categorized cleanly as `ErrorCategory::CompileError`.
pub fn execute_rust_in_sandbox(
    workspace: &SandboxWorkspace,
    entry_rs: &str,
    policy: &ResourcePolicy,
) -> BoResult<SandboxOutcome> {
    let bin_path = "target_bin";
    let rustc_bin = resolve_rustc_binary();
    let compile_cmd = vec![
        rustc_bin,
        "--edition".to_string(),
        "2021".to_string(),
        "-O".to_string(),
        entry_rs.to_string(),
        "-o".to_string(),
        bin_path.to_string(),
    ];
    let compile_out = execute_in_sandbox(workspace, &compile_cmd, policy)?;
    if compile_out.timed_out || compile_out.exit_code != Some(0) {
        return Ok(SandboxOutcome {
            error_category: if compile_out.timed_out {
                ErrorCategory::Timeout
            } else {
                ErrorCategory::CompileError
            },
            ..compile_out
        });
    }

    let run_cmd = vec![format!("./{bin_path}")];
    execute_in_sandbox(workspace, &run_cmd, policy)
}

/// Executes a POSIX `sh` or `bash` task script inside the stripped sandbox.
pub fn execute_shell_in_sandbox(
    workspace: &SandboxWorkspace,
    script_rel_path: &str,
    policy: &ResourcePolicy,
) -> BoResult<SandboxOutcome> {
    let cmd = vec!["/bin/sh".to_string(), script_rel_path.to_string()];
    execute_in_sandbox(workspace, &cmd, policy)
}
