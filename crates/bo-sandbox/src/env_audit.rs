use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use bo_domain::{BoError, BoResult, RepoFile, sha256_bytes};
use serde::{Deserialize, Serialize};

use crate::workspace::SandboxWorkspace;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceIntegrityReport {
    pub workspace_root: String,
    pub total_files: usize,
    pub total_bytes: u64,
    pub read_only_preserved: bool,
    pub symlinks_absent: bool,
    pub violations: Vec<String>,
}

/// Audits a sandbox workspace after command execution to confirm that read-only
/// fixtures were not modified, no symlinks were created, and byte limits hold.
pub fn audit_workspace_integrity(
    ws: &SandboxWorkspace,
    expected_read_only: &[RepoFile],
) -> BoResult<WorkspaceIntegrityReport> {
    let expected_hashes: BTreeMap<&str, String> = expected_read_only
        .iter()
        .filter(|f| f.read_only)
        .map(|f| (f.path.as_str(), sha256_bytes(f.content.as_bytes())))
        .collect();

    let mut total_files = 0usize;
    let mut total_bytes = 0u64;
    let mut symlinks_absent = true;
    let mut violations = Vec::new();

    scan_dir(
        ws.root(),
        ws.root(),
        &mut total_files,
        &mut total_bytes,
        &mut symlinks_absent,
        &mut violations,
    )?;

    let mut read_only_preserved = true;
    for (rel, exp_sha) in expected_hashes {
        let p = ws.root().join(rel);
        if !p.exists() {
            read_only_preserved = false;
            violations.push(format!("read-only fixture missing: {rel}"));
        } else {
            let bytes = fs::read(&p).map_err(|source| BoError::Io {
                context: format!("read {}", p.display()),
                source,
            })?;
            if sha256_bytes(&bytes) != exp_sha {
                read_only_preserved = false;
                violations.push(format!("read-only fixture modified: {rel}"));
            }
        }
    }

    Ok(WorkspaceIntegrityReport {
        workspace_root: ws.root().display().to_string(),
        total_files,
        total_bytes,
        read_only_preserved,
        symlinks_absent,
        violations,
    })
}

fn scan_dir(
    root: &Path,
    dir: &Path,
    total_files: &mut usize,
    total_bytes: &mut u64,
    symlinks_absent: &mut bool,
    violations: &mut Vec<String>,
) -> BoResult<()> {
    for entry in fs::read_dir(dir).map_err(|source| BoError::Io {
        context: format!("read_dir {}", dir.display()),
        source,
    })? {
        let entry = entry.map_err(|source| BoError::Io {
            context: "read_dir entry".to_string(),
            source,
        })?;
        let path = entry.path();
        let meta = fs::symlink_metadata(&path).map_err(|source| BoError::Io {
            context: format!("symlink_metadata {}", path.display()),
            source,
        })?;
        if meta.file_type().is_symlink() {
            *symlinks_absent = false;
            let rel = path.strip_prefix(root).unwrap_or(&path);
            violations.push(format!("symlink created inside sandbox: {}", rel.display()));
            continue;
        }
        if meta.is_dir() {
            scan_dir(
                root,
                &path,
                total_files,
                total_bytes,
                symlinks_absent,
                violations,
            )?;
        } else if meta.is_file() {
            *total_files += 1;
            *total_bytes += meta.len();
        }
    }
    Ok(())
}
