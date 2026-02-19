use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use bo_domain::{
    BoError, BoResult, ErrorCategory, RepoFile, ResourcePolicy, validate_relative_repo_path,
};
use tempfile::TempDir;

/// Ephemeral workspace directory backed by `tempfile::TempDir` for automatic cleanup.
/// Guarantees canonical path containment and read-only staging for protected fixtures.
pub struct SandboxWorkspace {
    _temp: TempDir,
    root: PathBuf,
    policy: ResourcePolicy,
}

impl SandboxWorkspace {
    pub fn create(policy: ResourcePolicy) -> BoResult<Self> {
        policy.validate()?;
        let temp = tempfile::Builder::new()
            .prefix("bo-sbx-")
            .tempdir()
            .map_err(|source| BoError::Io {
                context: "create sandbox tempdir".to_string(),
                source,
            })?;
        let root = temp.path().canonicalize().map_err(|source| BoError::Io {
            context: "canonicalize sandbox root".to_string(),
            source,
        })?;
        Ok(Self {
            _temp: temp,
            root,
            policy,
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn policy(&self) -> &ResourcePolicy {
        &self.policy
    }

    /// Resolves a relative path safely inside the workspace root, rejecting
    /// directory traversals or symlinks pointing outside `self.root`.
    pub fn resolve_contained(&self, rel: &str) -> BoResult<PathBuf> {
        validate_relative_repo_path(rel)?;
        let candidate = self.root.join(rel);
        let mut cur = self.root.clone();
        let components: Vec<&str> = rel.split('/').collect();
        for (idx, seg) in components.iter().enumerate() {
            cur.push(seg);
            if cur.exists() {
                let meta = fs::symlink_metadata(&cur).map_err(|source| BoError::Io {
                    context: format!("symlink_metadata {}", cur.display()),
                    source,
                })?;
                if meta.file_type().is_symlink() {
                    return Err(BoError::SandboxPolicy {
                        category: ErrorCategory::PolicyViolation,
                        detail: format!("symlink traversal denied at '{rel}'"),
                    });
                }
                if idx + 1 == components.len() {
                    let canon = cur.canonicalize().map_err(|source| BoError::Io {
                        context: format!("canonicalize {}", cur.display()),
                        source,
                    })?;
                    if !canon.starts_with(&self.root) {
                        return Err(BoError::SandboxPolicy {
                            category: ErrorCategory::PolicyViolation,
                            detail: format!("path escaped sandbox root: '{rel}'"),
                        });
                    }
                }
            }
        }
        Ok(candidate)
    }

    /// Stages repository files, enforcing read-only POSIX permissions when requested.
    pub fn stage_files(&self, files: &[RepoFile]) -> BoResult<()> {
        if files.len() > self.policy.max_output_files * 2 {
            return Err(BoError::ResourceExhausted {
                resource: "max_output_files".to_string(),
                detail: format!("staged file count {} exceeds sandbox cap", files.len()),
            });
        }
        for file in files {
            self.write_repo_file(file)?;
        }
        Ok(())
    }

    pub fn write_repo_file(&self, file: &RepoFile) -> BoResult<()> {
        if file.content.len() > self.policy.max_patch_bytes {
            return Err(BoError::ResourceExhausted {
                resource: "max_patch_bytes".to_string(),
                detail: format!(
                    "file '{}' size {} exceeds limit {}",
                    file.path,
                    file.content.len(),
                    self.policy.max_patch_bytes
                ),
            });
        }
        let target = self.resolve_contained(&file.path)?;
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|source| BoError::Io {
                context: format!("create_dir_all {}", parent.display()),
                source,
            })?;
        }
        if target.exists() {
            // Allow replacing read-only files only during staging/oracle verification.
            let perms = fs::Permissions::from_mode(0o644);
            let _ = fs::set_permissions(&target, perms);
        }
        fs::write(&target, file.content.as_bytes()).map_err(|source| BoError::Io {
            context: format!("write staged file {}", target.display()),
            source,
        })?;
        if file.read_only {
            let perms = fs::Permissions::from_mode(0o444);
            fs::set_permissions(&target, perms).map_err(|source| BoError::Io {
                context: format!("chmod 0444 {}", target.display()),
                source,
            })?;
        }
        Ok(())
    }

    /// Reads a contained file from the workspace as UTF-8.
    pub fn read_repo_file(&self, rel: &str) -> BoResult<String> {
        let target = self.resolve_contained(rel)?;
        if !target.exists() {
            return Err(BoError::NotFound {
                kind: "sandbox_file".to_string(),
                id: rel.to_string(),
            });
        }
        fs::read_to_string(&target).map_err(|source| BoError::Io {
            context: format!("read_repo_file {rel}"),
            source,
        })
    }

    /// Lists all relative file paths currently inside the workspace in sorted order.
    pub fn list_relative_files(&self) -> BoResult<Vec<String>> {
        let mut out = Vec::new();
        collect_files_recursive(&self.root, &self.root, &mut out)?;
        out.sort();
        Ok(out)
    }
}

fn collect_files_recursive(root: &Path, dir: &Path, out: &mut Vec<String>) -> BoResult<()> {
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
            context: format!("metadata {}", path.display()),
            source,
        })?;
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            if path.file_name().and_then(|n| n.to_str()) == Some("__pycache__") {
                continue;
            }
            collect_files_recursive(root, &path, out)?;
        } else if meta.is_file()
            && let Ok(rel) = path.strip_prefix(root)
        {
            out.push(rel.to_string_lossy().replace('\\', "/"));
        }
    }
    Ok(())
}
