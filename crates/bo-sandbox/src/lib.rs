pub mod fixtures;
pub mod oci;
pub mod runner;
pub mod tools;
pub mod workspace;

pub use fixtures::{
    SandboxSecurityAudit, SandboxSecurityProbeResult, run_inert_security_probes, run_isolated_files,
};
pub use oci::{OciRuntimeConfig, build_oci_spec, validate_oci_spec};
pub use runner::execute_in_sandbox;
pub use tools::RepoToolExecutor;
pub use workspace::SandboxWorkspace;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inert_security_probes_all_pass() {
        let audit = run_inert_security_probes().unwrap();
        for check in &audit.checks {
            assert!(check.passed, "probe failed: {check:?}");
        }
        assert!(audit.all_passed);
    }
}
