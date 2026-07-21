use std::fs;
use std::path::Path;

use bo_domain::{BoError, BoResult, canonical_sha256};
use serde::{Deserialize, Serialize};

use crate::campaign::file_sha256;

/// Verified file checksum entry for a deterministic evidence bundle artifact.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BundleFileChecksum {
    pub relative_path: String,
    pub size_bytes: u64,
    pub sha256: String,
}

/// Complete sorted inventory and integrity root of all artifacts in a bundle directory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BundleInventoryManifest {
    pub schema_version: String,
    pub bundle_dir: String,
    pub file_count: usize,
    pub total_bytes: u64,
    pub inventory_sha256: String,
    pub files: Vec<BundleFileChecksum>,
}

/// Computes sorted SHA-256 file checksums for all top-level artifacts inside `bundle_dir`
/// (excluding `BUNDLE_SHA256SUMS.txt` itself).
pub fn build_bundle_inventory(bundle_dir: &Path) -> BoResult<BundleInventoryManifest> {
    if !bundle_dir.is_dir() {
        return Err(BoError::NotFound {
            kind: "bundle_dir".to_string(),
            id: bundle_dir.display().to_string(),
        });
    }

    let mut names = Vec::new();
    for entry in fs::read_dir(bundle_dir).map_err(|source| BoError::Io {
        context: format!("read_dir {}", bundle_dir.display()),
        source,
    })? {
        let entry = entry.map_err(|source| BoError::Io {
            context: "bundle entry".to_string(),
            source,
        })?;
        let p = entry.path();
        if p.is_file() {
            if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                if name != "BUNDLE_SHA256SUMS.txt" {
                    names.push(name.to_string());
                }
            }
        }
    }
    names.sort();

    let mut files = Vec::with_capacity(names.len());
    let mut total_bytes = 0u64;
    for name in names {
        let path = bundle_dir.join(&name);
        let meta = fs::metadata(&path).map_err(|source| BoError::Io {
            context: format!("stat {}", path.display()),
            source,
        })?;
        let sz = meta.len();
        total_bytes += sz;
        let digest = file_sha256(&path)?;
        files.push(BundleFileChecksum {
            relative_path: name,
            size_bytes: sz,
            sha256: digest,
        });
    }

    let inv_hash = canonical_sha256(&files)?;
    Ok(BundleInventoryManifest {
        schema_version: "bo.bundle_inventory.v1".to_string(),
        bundle_dir: bundle_dir.display().to_string(),
        file_count: files.len(),
        total_bytes,
        inventory_sha256: inv_hash,
        files,
    })
}

/// Writes `BUNDLE_SHA256SUMS.txt` in standard `<sha256>  <filename>` format inside `bundle_dir`.
pub fn write_bundle_sha256sums(bundle_dir: &Path) -> BoResult<BundleInventoryManifest> {
    let inv = build_bundle_inventory(bundle_dir)?;
    let mut lines = Vec::with_capacity(inv.files.len());
    for f in &inv.files {
        lines.push(format!("{}  {}", f.sha256, f.relative_path));
    }
    let body = if lines.is_empty() {
        String::new()
    } else {
        format!("{}\n", lines.join("\n"))
    };
    fs::write(bundle_dir.join("BUNDLE_SHA256SUMS.txt"), body).map_err(|source| BoError::Io {
        context: "write BUNDLE_SHA256SUMS.txt".to_string(),
        source,
    })?;
    Ok(inv)
}

/// Verifies every file listed in `BUNDLE_SHA256SUMS.txt` matches current disk digests.
pub fn verify_bundle_sha256sums(bundle_dir: &Path) -> BoResult<usize> {
    let sums_path = bundle_dir.join("BUNDLE_SHA256SUMS.txt");
    let raw = fs::read_to_string(&sums_path).map_err(|source| BoError::Io {
        context: format!("read {}", sums_path.display()),
        source,
    })?;
    let mut checked = 0usize;
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut parts = trimmed.splitn(2, "  ");
        let expected = parts.next().unwrap_or("");
        let rel = parts.next().unwrap_or("");
        if expected.len() != 64 || rel.is_empty() {
            return Err(BoError::VerificationFailed {
                check: "bundle_sha256sums".to_string(),
                detail: format!("malformed checksum line: {trimmed}"),
            });
        }
        let target = bundle_dir.join(rel);
        let actual = file_sha256(&target)?;
        if actual != expected {
            return Err(BoError::VerificationFailed {
                check: "bundle_sha256sums".to_string(),
                detail: format!("checksum mismatch for '{rel}': expected {expected}, got {actual}"),
            });
        }
        checked += 1;
    }
    Ok(checked)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn bundle_checksums_detect_post_seal_modification() {
        let tmp = TempDir::new().unwrap();
        fs::write(tmp.path().join("summary.json"), r#"{"ok":true}"#).unwrap();
        fs::write(tmp.path().join("verdicts.jsonl"), "{}\n").unwrap();

        let inv = write_bundle_sha256sums(tmp.path()).unwrap();
        assert_eq!(inv.file_count, 2);
        assert_eq!(verify_bundle_sha256sums(tmp.path()).unwrap(), 2);

        fs::write(tmp.path().join("summary.json"), r#"{"ok":false}"#).unwrap();
        assert!(verify_bundle_sha256sums(tmp.path()).is_err());
    }
}
