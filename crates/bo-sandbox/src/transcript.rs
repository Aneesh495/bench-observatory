use bo_domain::{ErrorCategory, ResourcePolicy, SandboxOutcome};
use chrono::Utc;
use serde::{Deserialize, Serialize};

/// Auditable sandbox resource telemetry record attached to execution diagnostics.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SandboxTelemetryRecord {
    pub recorded_utc: String,
    pub isolation_mode: String,
    pub command: Vec<String>,
    pub exit_code: Option<i32>,
    pub wall_time_ms: u64,
    pub wall_budget_ms: u64,
    pub cpu_limit_secs: u64,
    pub memory_limit_mb: u64,
    pub stdout_bytes: usize,
    pub stderr_bytes: usize,
    pub stdout_truncated: bool,
    pub stderr_truncated: bool,
    pub network_enabled: bool,
    pub env_scrubbed: bool,
    pub error_category: ErrorCategory,
}

impl SandboxTelemetryRecord {
    pub fn from_outcome(
        command: &[String],
        policy: &ResourcePolicy,
        outcome: &SandboxOutcome,
    ) -> Self {
        Self {
            recorded_utc: Utc::now().to_rfc3339(),
            isolation_mode: outcome.isolation_mode.clone(),
            command: command.to_vec(),
            exit_code: outcome.exit_code,
            wall_time_ms: outcome.wall_time_ms,
            wall_budget_ms: policy.wall_timeout_ms,
            cpu_limit_secs: policy.cpu_time_secs,
            memory_limit_mb: policy.memory_limit_mb,
            stdout_bytes: outcome.stdout.len(),
            stderr_bytes: outcome.stderr.len(),
            stdout_truncated: outcome.stdout_truncated,
            stderr_truncated: outcome.stderr_truncated,
            network_enabled: outcome.network_enabled,
            env_scrubbed: !policy.allow_host_env,
            error_category: outcome.error_category,
        }
    }

    pub fn within_policy_bounds(&self) -> bool {
        !self.network_enabled && self.env_scrubbed
    }
}
