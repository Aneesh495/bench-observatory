use bo_domain::{BoError, BoResult, ResourcePolicy};
use serde::{Deserialize, Serialize};

/// Minimal OCI Runtime Specification v1.0.2 subset used to stage container
/// bundles and validate isolation invariants prior to execution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OciRuntimeConfig {
    pub oci_version: String,
    pub process: OciProcess,
    pub root: OciRoot,
    pub hostname: String,
    pub mounts: Vec<OciMount>,
    pub linux: OciLinux,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OciProcess {
    pub terminal: bool,
    pub args: Vec<String>,
    pub env: Vec<String>,
    pub cwd: String,
    pub no_new_privileges: bool,
    pub rlimits: Vec<OciRlimit>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OciRlimit {
    #[serde(rename = "type")]
    pub kind: String,
    pub hard: u64,
    pub soft: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OciRoot {
    pub path: String,
    pub readonly: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OciMount {
    pub destination: String,
    #[serde(rename = "type")]
    pub mount_type: String,
    pub source: String,
    pub options: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OciLinux {
    pub namespaces: Vec<OciNamespace>,
    pub resources: OciResources,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OciNamespace {
    #[serde(rename = "type")]
    pub kind: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OciResources {
    pub memory: OciMemoryLimit,
    pub pids: OciPidsLimit,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OciMemoryLimit {
    pub limit: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OciPidsLimit {
    pub limit: u64,
}

/// Builds an OCI Runtime Specification `config.json` conforming to `policy`.
pub fn build_oci_spec(command: &[String], policy: &ResourcePolicy) -> BoResult<OciRuntimeConfig> {
    policy.validate()?;
    let mut namespaces = vec![
        OciNamespace {
            kind: "pid".to_string(),
        },
        OciNamespace {
            kind: "ipc".to_string(),
        },
        OciNamespace {
            kind: "uts".to_string(),
        },
        OciNamespace {
            kind: "mount".to_string(),
        },
    ];
    if !policy.network_enabled {
        namespaces.push(OciNamespace {
            kind: "network".to_string(),
        });
    }

    Ok(OciRuntimeConfig {
        oci_version: "1.0.2".to_string(),
        process: OciProcess {
            terminal: false,
            args: if command.is_empty() {
                vec!["/bin/sh".to_string()]
            } else {
                command.to_vec()
            },
            env: vec![
                "PATH=/usr/local/bin:/usr/bin:/bin".to_string(),
                "LANG=C.UTF-8".to_string(),
                "HOME=/workspace".to_string(),
                "PYTHONDONTWRITEBYTECODE=1".to_string(),
                format!(
                    "BO_NETWORK={}",
                    if policy.network_enabled {
                        "enabled"
                    } else {
                        "disabled"
                    }
                ),
            ],
            cwd: "/workspace".to_string(),
            no_new_privileges: true,
            rlimits: vec![
                OciRlimit {
                    kind: "RLIMIT_CPU".to_string(),
                    hard: policy.cpu_time_secs,
                    soft: policy.cpu_time_secs,
                },
                OciRlimit {
                    kind: "RLIMIT_NOFILE".to_string(),
                    hard: 256,
                    soft: 256,
                },
                OciRlimit {
                    kind: "RLIMIT_FSIZE".to_string(),
                    hard: 32 * 1024 * 1024,
                    soft: 32 * 1024 * 1024,
                },
            ],
        },
        root: OciRoot {
            path: "rootfs".to_string(),
            readonly: true,
        },
        hostname: "bo-sandbox".to_string(),
        mounts: vec![
            OciMount {
                destination: "/proc".to_string(),
                mount_type: "proc".to_string(),
                source: "proc".to_string(),
                options: vec![
                    "nosuid".to_string(),
                    "noexec".to_string(),
                    "nodev".to_string(),
                ],
            },
            OciMount {
                destination: "/workspace".to_string(),
                mount_type: "bind".to_string(),
                source: "./workspace".to_string(),
                options: vec!["rbind".to_string(), "rw".to_string(), "nosuid".to_string()],
            },
        ],
        linux: OciLinux {
            namespaces,
            resources: OciResources {
                memory: OciMemoryLimit {
                    limit: policy.memory_limit_mb.saturating_mul(1024 * 1024),
                },
                pids: OciPidsLimit { limit: 64 },
            },
        },
    })
}

/// Enforces mandatory isolation invariants on an OCI runtime config.
pub fn validate_oci_spec(spec: &OciRuntimeConfig) -> BoResult<()> {
    if !spec.process.no_new_privileges {
        return Err(BoError::SandboxPolicy {
            category: bo_domain::ErrorCategory::PolicyViolation,
            detail: "OCI process.noNewPrivileges must be true".to_string(),
        });
    }
    if !spec.root.readonly {
        return Err(BoError::SandboxPolicy {
            category: bo_domain::ErrorCategory::PolicyViolation,
            detail: "OCI root.readonly must be true".to_string(),
        });
    }
    if !spec.linux.namespaces.iter().any(|n| n.kind == "network") {
        return Err(BoError::SandboxPolicy {
            category: bo_domain::ErrorCategory::NetworkBlocked,
            detail: "OCI linux.namespaces must include network namespace isolation".to_string(),
        });
    }
    Ok(())
}
