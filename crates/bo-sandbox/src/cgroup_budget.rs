use bo_domain::{ResourcePolicy, SandboxOutcome};
use serde::{Deserialize, Serialize};

/// Computed Linux cgroup v2 / Darwin rlimit configuration and post-run headroom telemetry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResourceHeadroomReport {
    pub wall_budget_ms: u64,
    pub wall_used_ms: u64,
    pub wall_utilization_ratio: f64,
    pub memory_limit_bytes: u64,
    pub cgroup_cpu_quota_line: String,
    pub cgroup_pids_max: u32,
    pub timeout_headroom_ok: bool,
    pub notes: Vec<String>,
}

/// Evaluates post-run sandbox telemetry against `ResourcePolicy` to quantify headroom
/// and flag runs approaching hard CPU/wall limits before silent timeouts accumulate.
pub fn analyze_sandbox_headroom(
    policy: &ResourcePolicy,
    outcome: &SandboxOutcome,
) -> ResourceHeadroomReport {
    let wall_budget = policy.wall_timeout_ms.max(1);
    let wall_ratio = (outcome.wall_time_ms as f64) / (wall_budget as f64);
    let mem_bytes = policy.memory_limit_mb.saturating_mul(1024 * 1024);

    // cgroup v2 cpu.max format: `<quota_us> <period_us>` (100ms period).
    let period_us = 100_000u64;
    let quota_us = period_us.saturating_mul(policy.cpu_time_secs.clamp(1, 4));
    let cpu_line = format!("{quota_us} {period_us}");

    let mut notes = Vec::new();
    let timeout_ok = !outcome.timed_out && wall_ratio < 0.85;
    if outcome.timed_out {
        notes.push("sandbox process exceeded hard wall_timeout_ms and was killed".to_string());
    } else if wall_ratio >= 0.85 {
        notes.push(format!(
            "execution consumed {:.1}% of wall timeout budget",
            wall_ratio * 100.0
        ));
    }
    if outcome.stdout_truncated || outcome.stderr_truncated {
        notes.push("process output truncated at sandbox capture ceiling".to_string());
    }

    ResourceHeadroomReport {
        wall_budget_ms: wall_budget,
        wall_used_ms: outcome.wall_time_ms,
        wall_utilization_ratio: wall_ratio,
        memory_limit_bytes: mem_bytes,
        cgroup_cpu_quota_line: cpu_line,
        cgroup_pids_max: 64,
        timeout_headroom_ok: timeout_ok,
        notes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bo_domain::ErrorCategory;

    #[test]
    fn flags_high_wall_utilization_and_truncation() {
        let policy = ResourcePolicy {
            wall_timeout_ms: 1000,
            ..ResourcePolicy::default()
        };
        let out = SandboxOutcome {
            exit_code: Some(0),
            timed_out: false,
            stdout_truncated: true,
            stderr_truncated: false,
            stdout: String::new(),
            stderr: String::new(),
            wall_time_ms: 900,
            cpu_limit_secs: 5,
            memory_limit_mb: 256,
            network_enabled: false,
            isolation_mode: "subprocess".into(),
            error_category: ErrorCategory::None,
        };
        let rep = analyze_sandbox_headroom(&policy, &out);
        assert!(!rep.timeout_headroom_ok);
        assert_eq!(rep.notes.len(), 2);
    }
}
