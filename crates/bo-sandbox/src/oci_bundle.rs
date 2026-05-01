use std::fs;
use std::path::Path;
use std::process::Command;

use bo_domain::{BoError, BoResult, TaskBundle, sha256_str};
use serde::{Deserialize, Serialize};

use crate::oci::{OciRuntimeConfig, build_oci_spec, validate_oci_spec};

/// Summary of an exported OCI runtime bundle staged on disk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OciBundleExport {
    pub task_id: String,
    pub bundle_dir: String,
    pub config_sha256: String,
    pub oci_runtime_available: Option<String>,
    pub spec: OciRuntimeConfig,
}

/// Detects whether a local OCI container runtime (`runc`, `crun`, or `docker`)
/// is available on PATH, or reports `None` when running in portable Unix isolation mode.
pub fn detect_oci_runtime() -> Option<String> {
    for bin in ["runc", "crun", "podman", "docker"] {
        if let Ok(out) = Command::new("which").arg(bin).output()
            && out.status.success()
        {
            let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !p.is_empty() {
                return Some(bin.to_string());
            }
        }
    }
    None
}

/// Exports a complete OCI Runtime Specification bundle (`config.json`, `rootfs/`,
/// `workspace/`) for `task` into `out_dir`, validating network and privilege isolation.
pub fn export_task_oci_bundle(task: &TaskBundle, out_dir: &Path) -> BoResult<OciBundleExport> {
    let cmd = if task.hidden_spec.test_command.is_empty() {
        vec!["/bin/sh".to_string()]
    } else {
        task.hidden_spec.test_command.clone()
    };
    let spec = build_oci_spec(&cmd, &task.resource_policy)?;
    validate_oci_spec(&spec)?;

    let rootfs_dir = out_dir.join("rootfs");
    let ws_dir = out_dir.join("workspace");
    fs::create_dir_all(&rootfs_dir).map_err(|source| BoError::Io {
        context: format!("create_dir_all {}", rootfs_dir.display()),
        source,
    })?;
    fs::create_dir_all(&ws_dir).map_err(|source| BoError::Io {
        context: format!("create_dir_all {}", ws_dir.display()),
        source,
    })?;

    for f in &task.displayed_input.starter_files {
        let p = ws_dir.join(&f.path);
        if let Some(parent) = p.parent() {
            fs::create_dir_all(parent).map_err(|source| BoError::Io {
                context: format!("create_dir_all {}", parent.display()),
                source,
            })?;
        }
        fs::write(&p, f.content.as_bytes()).map_err(|source| BoError::Io {
            context: format!("write oci starter {}", p.display()),
            source,
        })?;
    }

    let cfg_json =
        serde_json::to_string_pretty(&spec).map_err(|source| BoError::Serialization {
            context: "encode OCI config.json".to_string(),
            source,
        })?;
    let cfg_sha = sha256_str(&cfg_json);
    fs::write(out_dir.join("config.json"), cfg_json.as_bytes()).map_err(|source| BoError::Io {
        context: "write OCI config.json".to_string(),
        source,
    })?;

    Ok(OciBundleExport {
        task_id: task.task_id.clone(),
        bundle_dir: out_dir.display().to_string(),
        config_sha256: cfg_sha,
        oci_runtime_available: detect_oci_runtime(),
        spec,
    })
}
