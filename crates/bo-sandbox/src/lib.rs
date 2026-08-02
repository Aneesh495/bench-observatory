pub mod cgroup_budget;
pub mod diff_engine;
pub mod env_audit;
pub mod fixtures;
pub mod oci;
pub mod oci_bundle;
pub mod runner;
pub mod rust_bash_runner;
pub mod seccomp_profile;
pub mod static_guard;
pub mod tools;
pub mod transcript;
pub mod workspace;

pub use cgroup_budget::{ResourceHeadroomReport, analyze_sandbox_headroom};
pub use diff_engine::{
    DiffHunk, DiffLine, DiffMetrics, FilePatch, apply_file_patches, parse_unified_diff,
    render_line_diff,
};
pub use env_audit::{WorkspaceIntegrityReport, audit_workspace_integrity};
pub use fixtures::{
    SandboxSecurityAudit, SandboxSecurityProbeResult, run_inert_security_probes, run_isolated_files,
};
pub use oci::{OciRuntimeConfig, build_oci_spec, validate_oci_spec};
pub use oci_bundle::{OciBundleExport, detect_oci_runtime, export_task_oci_bundle};
pub use runner::execute_in_sandbox;
pub use rust_bash_runner::{execute_rust_in_sandbox, execute_shell_in_sandbox};
pub use seccomp_profile::{
    SandboxEnforcementProfile, SeccompPolicySpec, build_sandbox_enforcement_profile,
    validate_resource_policy_bounds,
};
pub use static_guard::{StaticSecurityFinding, StaticSecurityReport, scan_candidate_security};
pub use tools::RepoToolExecutor;
pub use transcript::SandboxTelemetryRecord;
pub use workspace::SandboxWorkspace;

#[cfg(test)]
mod tests {
    use super::*;
    use bo_domain::{RepoFile, ResourcePolicy, TaskLanguage};

    #[test]
    fn inert_security_probes_all_pass() {
        let audit = run_inert_security_probes().unwrap();
        for check in &audit.checks {
            assert!(check.passed, "probe failed: {check:?}");
        }
        assert!(audit.all_passed);
    }

    #[test]
    fn unified_diff_parse_apply_and_render_roundtrip() {
        let base = vec![RepoFile {
            path: "src/app.py".into(),
            content: "def add(a, b):\n    return a - b\n".into(),
            read_only: false,
        }];
        let after = "def add(a, b):\n    return a + b\n";
        let diff = render_line_diff("src/app.py", &base[0].content, after);
        let parsed = parse_unified_diff(&diff).unwrap();
        let (patched, metrics) = apply_file_patches(&base, &parsed).unwrap();
        assert_eq!(patched[0].content, after);
        assert_eq!(metrics.lines_added, 1);
        assert_eq!(metrics.lines_removed, 1);
    }

    #[test]
    fn static_security_scanner_flags_disallowed_network_imports() {
        let files = vec![RepoFile {
            path: "src/sol.py".into(),
            content: "import socket\ns = socket.socket()\n".into(),
            read_only: false,
        }];
        let rep = scan_candidate_security(&files, TaskLanguage::Python);
        assert!(!rep.safe);
        assert_eq!(rep.findings[0].rule_id, "PY_NET_SOCKET");
    }

    #[test]
    fn rust_and_shell_sandbox_runners_execute_cleanly() {
        let policy = ResourcePolicy::default();
        let ws = SandboxWorkspace::create(policy.clone()).unwrap();
        ws.write_repo_file(&RepoFile {
            path: "main.rs".into(),
            content: "fn main() { println!(\"rust-ok\"); }\n".into(),
            read_only: false,
        })
        .unwrap();
        let rs_out = execute_rust_in_sandbox(&ws, "main.rs", &policy).unwrap();
        assert_eq!(rs_out.exit_code, Some(0));
        assert_eq!(rs_out.stdout.trim(), "rust-ok");

        ws.write_repo_file(&RepoFile {
            path: "run.sh".into(),
            content: "echo sh-ok\n".into(),
            read_only: false,
        })
        .unwrap();
        let sh_out = execute_shell_in_sandbox(&ws, "run.sh", &policy).unwrap();
        assert_eq!(sh_out.exit_code, Some(0));
        assert_eq!(sh_out.stdout.trim(), "sh-ok");
    }
}
