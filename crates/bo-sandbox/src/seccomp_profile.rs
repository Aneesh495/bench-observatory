use bo_domain::{BoError, BoResult, ResourcePolicy, TaskLanguage};
use serde::{Deserialize, Serialize};

/// Linux OCI/seccomp-bpf syscall restriction summary paired with blocked families.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeccompPolicySpec {
    pub default_action: String,
    pub architectures: Vec<String>,
    pub allowed_syscalls: Vec<String>,
    pub explicitly_blocked_syscalls: Vec<String>,
    pub network_syscalls_disabled: bool,
}

/// Generated macOS Seatbelt (SBPL) + Linux seccomp bundle for repeatable isolation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SandboxEnforcementProfile {
    pub language: TaskLanguage,
    pub seccomp: SeccompPolicySpec,
    pub macos_sbpl_profile: String,
    pub max_memory_mb: u64,
    pub wall_timeout_ms: u64,
    pub max_output_bytes: usize,
}

const NETWORK_AND_PRIV_SYSCALLS: &[&str] = &[
    "socket",
    "socketpair",
    "bind",
    "connect",
    "listen",
    "accept",
    "accept4",
    "sendto",
    "recvfrom",
    "ptrace",
    "mount",
    "umount2",
    "pivot_root",
    "kexec_load",
];

fn base_allowed_syscalls(language: TaskLanguage) -> Vec<String> {
    let mut list: Vec<&str> = vec![
        "read",
        "write",
        "openat",
        "close",
        "fstat",
        "newfstatat",
        "lseek",
        "mmap",
        "mprotect",
        "munmap",
        "brk",
        "rt_sigaction",
        "rt_sigprocmask",
        "rt_sigreturn",
        "ioctl",
        "access",
        "pread64",
        "getpid",
        "getuid",
        "geteuid",
        "getgid",
        "getegid",
        "getrandom",
        "clock_gettime",
        "futex",
        "set_tid_address",
        "set_robust_list",
        "rseq",
        "prlimit64",
        "arch_prctl",
        "execve",
        "wait4",
        "exit",
        "exit_group",
        "fcntl",
        "dup2",
        "pipe2",
        "getdents64",
        "getcwd",
    ];
    match language {
        TaskLanguage::NodeJs => {
            list.extend([
                "epoll_create1",
                "epoll_ctl",
                "epoll_wait",
                "eventfd2",
                "clone3",
            ]);
        }
        TaskLanguage::Rust => {
            list.extend(["statx", "readlinkat", "unlinkat", "renameat2", "clone3"]);
        }
        TaskLanguage::Bash => {
            list.extend(["clone", "vfork", "readlink"]);
        }
        _ => {}
    }
    list.into_iter().map(String::from).collect()
}

/// Validates a `ResourcePolicy` envelope so runaway timeouts or memory ceilings fail closed.
pub fn validate_resource_policy_bounds(policy: &ResourcePolicy) -> BoResult<()> {
    if policy.wall_timeout_ms == 0 || policy.wall_timeout_ms > 300_000 {
        return Err(BoError::Validation {
            field: "wall_timeout_ms".to_string(),
            message: format!(
                "wall_timeout_ms {} must be in 1..=300000",
                policy.wall_timeout_ms
            ),
        });
    }
    if policy.memory_limit_mb < 32 || policy.memory_limit_mb > 16_384 {
        return Err(BoError::Validation {
            field: "memory_limit_mb".to_string(),
            message: format!(
                "memory_limit_mb {} must be in 32..=16384",
                policy.memory_limit_mb
            ),
        });
    }
    if policy.max_stdout_bytes == 0 || policy.max_stdout_bytes > 16 * 1024 * 1024 {
        return Err(BoError::Validation {
            field: "max_stdout_bytes".to_string(),
            message: "max_stdout_bytes must be within 1B..=16MiB".to_string(),
        });
    }
    Ok(())
}

/// Builds a strict fail-closed seccomp + SBPL enforcement profile bound to `workspace_root`.
pub fn build_sandbox_enforcement_profile(
    language: TaskLanguage,
    policy: &ResourcePolicy,
    workspace_root: &str,
) -> BoResult<SandboxEnforcementProfile> {
    validate_resource_policy_bounds(policy)?;
    let allowed = base_allowed_syscalls(language);
    let blocked: Vec<String> = NETWORK_AND_PRIV_SYSCALLS
        .iter()
        .map(|s| (*s).to_string())
        .collect();
    let net_disabled = blocked.iter().all(|b| !allowed.iter().any(|a| a == b));

    let escaped_root = workspace_root.replace('"', "\\\"");
    let sbpl = format!(
        "(version 1)\n\
         (deny default)\n\
         (deny network*)\n\
         (allow process-exec process-fork)\n\
         (allow file-read* (subpath \"/usr\") (subpath \"/System\") (subpath \"/bin\") (subpath \"{escaped_root}\"))\n\
         (allow file-write* (subpath \"{escaped_root}/src\"))\n\
         (allow sysctl-read)\n"
    );

    Ok(SandboxEnforcementProfile {
        language,
        seccomp: SeccompPolicySpec {
            default_action: "SCMP_ACT_ERRNO".to_string(),
            architectures: vec![
                "SCMP_ARCH_X86_64".to_string(),
                "SCMP_ARCH_AARCH64".to_string(),
            ],
            allowed_syscalls: allowed,
            explicitly_blocked_syscalls: blocked,
            network_syscalls_disabled: net_disabled,
        },
        macos_sbpl_profile: sbpl,
        max_memory_mb: policy.memory_limit_mb,
        wall_timeout_ms: policy.wall_timeout_ms,
        max_output_bytes: policy.max_stdout_bytes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_fail_closed_seccomp_and_sbpl_profiles() {
        let policy = ResourcePolicy::default();
        let prof =
            build_sandbox_enforcement_profile(TaskLanguage::Python, &policy, "/tmp/sandbox/ws1")
                .unwrap();
        assert!(prof.seccomp.network_syscalls_disabled);
        assert_eq!(prof.seccomp.default_action, "SCMP_ACT_ERRNO");
        assert!(prof.macos_sbpl_profile.contains("(deny network*)"));
        assert!(
            !prof
                .seccomp
                .allowed_syscalls
                .contains(&"socket".to_string())
        );
    }

    #[test]
    fn rejects_excessive_or_zero_resource_bounds() {
        let policy = ResourcePolicy {
            memory_limit_mb: 4,
            ..ResourcePolicy::default()
        };
        assert!(validate_resource_policy_bounds(&policy).is_err());
    }
}
