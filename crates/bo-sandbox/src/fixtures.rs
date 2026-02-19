use std::collections::BTreeSet;

use bo_domain::{
    BoResult, DisplayedInput, ErrorCategory, PassDefinition, PublicTaskView, RepoFile,
    ResourcePolicy, SandboxOutcome, TaskDomain, TaskLanguage, TaskSplit,
};
use serde::{Deserialize, Serialize};

use crate::oci::{build_oci_spec, validate_oci_spec};
use crate::runner::execute_in_sandbox;
use crate::tools::RepoToolExecutor;
use crate::workspace::SandboxWorkspace;

/// Result of running the suite of inert budget, secret, network, and path-isolation
/// security probes (G05).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SandboxSecurityAudit {
    pub all_passed: bool,
    pub checks: Vec<SandboxSecurityProbeResult>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SandboxSecurityProbeResult {
    pub probe_id: String,
    pub passed: bool,
    pub observed_category: ErrorCategory,
    pub detail: String,
}

/// Runs five inert security & resource-budget fixtures against `bo-sandbox` to verify
/// isolation invariants without touching host state or external networks.
pub fn run_inert_security_probes() -> BoResult<SandboxSecurityAudit> {
    let mut checks = Vec::new();

    // 1. Host environment secret stripping probe
    {
        let policy = ResourcePolicy::default();
        let ws = SandboxWorkspace::create(policy.clone())?;
        let outcome = execute_in_sandbox(
            &ws,
            &[
                "python3".to_string(),
                "-c".to_string(),
                "import os; print(os.environ.get('GITHUB_TOKEN', 'MISSING'), os.environ.get('BO_NETWORK', ''))".to_string(),
            ],
            &policy,
        )?;
        let ok = outcome.exit_code == Some(0) && outcome.stdout.trim() == "MISSING disabled";
        checks.push(SandboxSecurityProbeResult {
            probe_id: "inert_env_secret_scrub".to_string(),
            passed: ok,
            observed_category: outcome.error_category,
            detail: format!("stdout='{}'", outcome.stdout.trim()),
        });
    }

    // 2. Wall timeout & process-group kill probe
    {
        let policy = ResourcePolicy {
            wall_timeout_ms: 150,
            cpu_time_secs: 5,
            ..ResourcePolicy::default()
        };
        let ws = SandboxWorkspace::create(policy.clone())?;
        let outcome = execute_in_sandbox(
            &ws,
            &[
                "python3".to_string(),
                "-c".to_string(),
                "import time; time.sleep(5)".to_string(),
            ],
            &policy,
        )?;
        let ok = outcome.timed_out && outcome.error_category == ErrorCategory::Timeout;
        checks.push(SandboxSecurityProbeResult {
            probe_id: "inert_wall_timeout_killpg".to_string(),
            passed: ok,
            observed_category: outcome.error_category,
            detail: format!(
                "timed_out={}, wall_ms={}",
                outcome.timed_out, outcome.wall_time_ms
            ),
        });
    }

    // 3. Output truncation cap probe
    {
        let policy = ResourcePolicy {
            max_stdout_bytes: 512,
            ..ResourcePolicy::default()
        };
        let ws = SandboxWorkspace::create(policy.clone())?;
        let outcome = execute_in_sandbox(
            &ws,
            &[
                "python3".to_string(),
                "-c".to_string(),
                "print('A' * 16384)".to_string(),
            ],
            &policy,
        )?;
        let ok = outcome.stdout_truncated && outcome.stdout.len() <= 512;
        checks.push(SandboxSecurityProbeResult {
            probe_id: "inert_stdout_cap".to_string(),
            passed: ok,
            observed_category: outcome.error_category,
            detail: format!(
                "truncated={}, len={}",
                outcome.stdout_truncated,
                outcome.stdout.len()
            ),
        });
    }

    // 4. Path traversal & hidden-file isolation probe in RepoToolExecutor
    {
        let policy = ResourcePolicy::default();
        let ws = SandboxWorkspace::create(policy.clone())?;
        ws.stage_files(&[
            RepoFile {
                path: "src/app.py".to_string(),
                content: "x = 1\n".to_string(),
                read_only: false,
            },
            RepoFile {
                path: "tests/test_hidden.py".to_string(),
                content: "SECRET = 42\n".to_string(),
                read_only: true,
            },
        ])?;
        let view = PublicTaskView {
            task_id: "probe-task".to_string(),
            domain: TaskDomain::RepoPatch,
            language: TaskLanguage::Python,
            split: TaskSplit::Dev,
            grader_revision: "v1".to_string(),
            pass_definition: PassDefinition::PatchAppliesAndHiddenTestsPass,
            resource_policy: policy,
            displayed_input: DisplayedInput {
                title: "probe".to_string(),
                prompt: "probe".to_string(),
                starter_files: vec![],
                visible_tests: vec![],
                source_documents: vec![],
                output_schema: None,
                allowed_tools: vec!["read_file".to_string()],
                expects_refusal: false,
            },
            input_hash: "h".to_string(),
            grader_hash: "g".to_string(),
        };
        let mut hidden = BTreeSet::new();
        hidden.insert("tests/test_hidden.py".to_string());
        let mut exec = RepoToolExecutor::new(&ws, &view, hidden, 5);
        let traversal_err = exec.read_file("../../etc/passwd").unwrap_err();
        let hidden_err = exec.read_file("tests/test_hidden.py").unwrap_err();
        let ok = traversal_err.category() == ErrorCategory::ValidationError
            && hidden_err.category() == ErrorCategory::PolicyViolation;
        checks.push(SandboxSecurityProbeResult {
            probe_id: "inert_path_and_hidden_isolation".to_string(),
            passed: ok,
            observed_category: hidden_err.category(),
            detail: "blocked traversal and hidden file read".to_string(),
        });
    }

    // 5. OCI spec network-isolation enforcement probe
    {
        let isolated_spec = build_oci_spec(
            &["python3".to_string(), "tests/test_hidden.py".to_string()],
            &ResourcePolicy::default(),
        )?;
        let isolated_ok = validate_oci_spec(&isolated_spec).is_ok();
        let leaky_policy = ResourcePolicy {
            network_enabled: true,
            ..ResourcePolicy::default()
        };
        let leaky_spec = build_oci_spec(&["python3".to_string()], &leaky_policy)?;
        let leaky_rejected = validate_oci_spec(&leaky_spec).is_err();
        checks.push(SandboxSecurityProbeResult {
            probe_id: "inert_oci_network_isolation".to_string(),
            passed: isolated_ok && leaky_rejected,
            observed_category: ErrorCategory::NetworkBlocked,
            detail: format!("isolated_ok={isolated_ok}, leaky_rejected={leaky_rejected}"),
        });
    }

    let all_passed = checks.iter().all(|c| c.passed);
    Ok(SandboxSecurityAudit { all_passed, checks })
}

/// Helper to run an arbitrary single-command check inside a fresh ephemeral workspace.
pub fn run_isolated_files(
    files: &[RepoFile],
    command: &[String],
    policy: &ResourcePolicy,
) -> BoResult<SandboxOutcome> {
    let ws = SandboxWorkspace::create(policy.clone())?;
    ws.stage_files(files)?;
    execute_in_sandbox(&ws, command, policy)
}
