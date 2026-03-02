use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use bo_domain::{
    AuthoringDraft, BoError, BoResult, ReceiptSigner, SealedSuiteManifest, SealedTaskRecord,
    TaskBundle, TaskDomain, TaskHashes, TaskSplit,
};
use chrono::Utc;

/// On-disk and in-memory catalog of immutable task bundles plus an optional
/// frozen cryptographic split seal.
#[derive(Debug, Clone)]
pub struct TaskCatalog {
    pub suite_id: String,
    pub tasks: Vec<TaskBundle>,
    pub sealed_manifest: Option<SealedSuiteManifest>,
}

impl TaskCatalog {
    pub fn new(suite_id: impl Into<String>, tasks: Vec<TaskBundle>) -> BoResult<Self> {
        let mut seen = BTreeSet::new();
        for task in &tasks {
            task.validate()?;
            if !seen.insert(task.task_id.clone()) {
                return Err(BoError::Validation {
                    field: "task_id".to_string(),
                    message: format!("duplicate task_id '{}' in catalog", task.task_id),
                });
            }
        }
        Ok(Self {
            suite_id: suite_id.into(),
            tasks,
            sealed_manifest: None,
        })
    }

    /// Loads a suite directory containing `tasks/*.json` and optional `sealed_manifest.json`.
    pub fn load_from_dir(dir: &Path) -> BoResult<Self> {
        let meta_path = dir.join("suite_meta.json");
        let suite_id = if meta_path.exists() {
            let raw = fs::read_to_string(&meta_path).map_err(|source| BoError::Io {
                context: format!("read {}", meta_path.display()),
                source,
            })?;
            let val: serde_json::Value =
                serde_json::from_str(&raw).map_err(|source| BoError::Serialization {
                    context: "parse suite_meta.json".to_string(),
                    source,
                })?;
            val.get("suite_id")
                .and_then(|s| s.as_str())
                .unwrap_or("observatory-suite")
                .to_string()
        } else {
            "observatory-suite".to_string()
        };

        let tasks_dir = dir.join("tasks");
        if !tasks_dir.exists() {
            return Err(BoError::NotFound {
                kind: "suite_tasks_dir".to_string(),
                id: tasks_dir.display().to_string(),
            });
        }

        let mut paths = Vec::new();
        for entry in fs::read_dir(&tasks_dir).map_err(|source| BoError::Io {
            context: format!("read_dir {}", tasks_dir.display()),
            source,
        })? {
            let entry = entry.map_err(|source| BoError::Io {
                context: "read_dir entry".to_string(),
                source,
            })?;
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) == Some("json") {
                paths.push(path);
            }
        }
        paths.sort();

        let mut tasks = Vec::with_capacity(paths.len());
        for path in paths {
            let raw = fs::read_to_string(&path).map_err(|source| BoError::Io {
                context: format!("read {}", path.display()),
                source,
            })?;
            let bundle: TaskBundle =
                serde_json::from_str(&raw).map_err(|source| BoError::Serialization {
                    context: format!("decode task {}", path.display()),
                    source,
                })?;
            bundle.validate()?;
            tasks.push(bundle);
        }

        let mut catalog = Self::new(suite_id, tasks)?;
        let seal_path = dir.join("sealed_manifest.json");
        if seal_path.exists() {
            let raw = fs::read_to_string(&seal_path).map_err(|source| BoError::Io {
                context: format!("read {}", seal_path.display()),
                source,
            })?;
            let manifest: SealedSuiteManifest =
                serde_json::from_str(&raw).map_err(|source| BoError::Serialization {
                    context: "decode sealed_manifest.json".to_string(),
                    source,
                })?;
            catalog.sealed_manifest = Some(manifest);
        }
        Ok(catalog)
    }

    /// Writes every task bundle and suite metadata atomically to `dir`.
    pub fn save_to_dir(&self, dir: &Path) -> BoResult<()> {
        let tasks_dir = dir.join("tasks");
        fs::create_dir_all(&tasks_dir).map_err(|source| BoError::Io {
            context: format!("create_dir_all {}", tasks_dir.display()),
            source,
        })?;

        let meta = serde_json::json!({
            "schema_version": "bo.suite.v1",
            "suite_id": self.suite_id,
            "task_count": self.tasks.len(),
            "saved_utc": Utc::now().to_rfc3339(),
        });
        atomic_write_json(&dir.join("suite_meta.json"), &meta)?;

        for task in &self.tasks {
            task.validate()?;
            let path = tasks_dir.join(format!("{}.json", task.task_id));
            atomic_write_json(&path, task)?;
        }

        if let Some(manifest) = &self.sealed_manifest {
            atomic_write_json(&dir.join("sealed_manifest.json"), manifest)?;
        }
        Ok(())
    }

    /// Authors and validates a new task bundle from a draft, rejecting modifications
    /// if the suite is already sealed with the same `task_id`.
    pub fn author_task(&mut self, draft: AuthoringDraft) -> BoResult<TaskBundle> {
        if let Some(manifest) = &self.sealed_manifest
            && manifest.tasks.iter().any(|t| t.task_id == draft.task_id)
        {
            return Err(BoError::SealedImmutabilityViolation {
                task_id: draft.task_id,
                reason: "cannot overwrite a task already committed to sealed_manifest.json"
                    .to_string(),
            });
        }
        if self.tasks.iter().any(|t| t.task_id == draft.task_id) {
            return Err(BoError::Validation {
                field: "task_id".to_string(),
                message: format!("task '{}' already exists in catalog", draft.task_id),
            });
        }

        let mut bundle = TaskBundle {
            schema_version: "bo.task.v1".to_string(),
            task_id: draft.task_id,
            domain: draft.domain,
            language: draft.language,
            split: draft.split,
            grader_revision: draft.grader_revision,
            pass_definition: draft.pass_definition,
            resource_policy: draft.resource_policy.unwrap_or_default(),
            displayed_input: draft.displayed_input,
            hidden_spec: draft.hidden_spec,
            oracle_spec: draft.oracle_spec,
            provenance: draft.provenance,
            tags: draft.tags,
            hashes: TaskHashes {
                input_hash: String::new(),
                hidden_hash: String::new(),
                oracle_hash: String::new(),
                grader_hash: String::new(),
                bundle_hash: String::new(),
            },
        };
        bundle.finalize_hashes()?;
        bundle.validate()?;
        self.tasks.push(bundle.clone());
        Ok(bundle)
    }

    /// Freezes question and validator hashes into a signed `SealedSuiteManifest`
    /// before benchmark results are observed.
    pub fn seal_suite(&mut self, signer: &ReceiptSigner) -> BoResult<SealedSuiteManifest> {
        let mut records: Vec<SealedTaskRecord> = self
            .tasks
            .iter()
            .map(|t| {
                t.validate()?;
                Ok(SealedTaskRecord {
                    task_id: t.task_id.clone(),
                    domain: t.domain,
                    split: t.split,
                    grader_revision: t.grader_revision.clone(),
                    input_hash: t.hashes.input_hash.clone(),
                    hidden_hash: t.hashes.hidden_hash.clone(),
                    oracle_hash: t.hashes.oracle_hash.clone(),
                    grader_hash: t.hashes.grader_hash.clone(),
                    bundle_hash: t.hashes.bundle_hash.clone(),
                })
            })
            .collect::<BoResult<Vec<_>>>()?;
        records.sort_by(|a, b| a.task_id.cmp(&b.task_id));

        let mut domain_counts: BTreeMap<String, usize> = BTreeMap::new();
        let mut dev_tasks = 0usize;
        let mut held_out_tasks = 0usize;
        for rec in &records {
            *domain_counts
                .entry(rec.domain.as_str().to_string())
                .or_insert(0) += 1;
            match rec.split {
                TaskSplit::Dev => dev_tasks += 1,
                TaskSplit::HeldOut => held_out_tasks += 1,
            }
        }

        let merkle_root = SealedSuiteManifest::compute_merkle_root(&records);
        let frozen_utc = Utc::now().to_rfc3339();
        let unsigned_payload = serde_json::json!({
            "schema_version": "bo.seal.v1",
            "suite_id": self.suite_id,
            "frozen_utc": frozen_utc,
            "total_tasks": records.len(),
            "dev_tasks": dev_tasks,
            "held_out_tasks": held_out_tasks,
            "domain_counts": domain_counts,
            "merkle_root": merkle_root,
            "tasks": records,
            "signing_key_id": signer.key_id(),
        });
        let signature_hex = signer.sign_canonical(&unsigned_payload)?;

        let manifest = SealedSuiteManifest {
            schema_version: "bo.seal.v1".to_string(),
            suite_id: self.suite_id.clone(),
            frozen_utc,
            total_tasks: records.len(),
            dev_tasks,
            held_out_tasks,
            domain_counts,
            merkle_root,
            tasks: records,
            signing_key_id: signer.key_id().to_string(),
            signature_hex,
        };
        self.sealed_manifest = Some(manifest.clone());
        Ok(manifest)
    }

    /// Independently verifies that every task in the catalog matches the signed
    /// `SealedSuiteManifest` and Merkle root.
    pub fn verify_sealed_manifest(&self, signer: &ReceiptSigner) -> BoResult<()> {
        let manifest =
            self.sealed_manifest
                .as_ref()
                .ok_or_else(|| BoError::VerificationFailed {
                    check: "sealed_manifest_present".to_string(),
                    detail: "suite has not been sealed with sealed_manifest.json".to_string(),
                })?;

        let unsigned_payload = serde_json::json!({
            "schema_version": manifest.schema_version,
            "suite_id": manifest.suite_id,
            "frozen_utc": manifest.frozen_utc,
            "total_tasks": manifest.total_tasks,
            "dev_tasks": manifest.dev_tasks,
            "held_out_tasks": manifest.held_out_tasks,
            "domain_counts": manifest.domain_counts,
            "merkle_root": manifest.merkle_root,
            "tasks": manifest.tasks,
            "signing_key_id": manifest.signing_key_id,
        });
        if !signer.verify_canonical(&unsigned_payload, &manifest.signature_hex)? {
            return Err(BoError::VerificationFailed {
                check: "sealed_manifest_signature".to_string(),
                detail: "HMAC signature mismatch on sealed_manifest.json".to_string(),
            });
        }

        let recomputed_root = SealedSuiteManifest::compute_merkle_root(&manifest.tasks);
        if recomputed_root != manifest.merkle_root {
            return Err(BoError::VerificationFailed {
                check: "sealed_merkle_root".to_string(),
                detail: format!(
                    "expected merkle root {}, got {}",
                    manifest.merkle_root, recomputed_root
                ),
            });
        }

        let by_id: BTreeMap<&str, &TaskBundle> =
            self.tasks.iter().map(|t| (t.task_id.as_str(), t)).collect();
        if by_id.len() != manifest.tasks.len() {
            return Err(BoError::VerificationFailed {
                check: "sealed_task_count".to_string(),
                detail: format!(
                    "catalog has {} tasks but seal commits to {}",
                    by_id.len(),
                    manifest.tasks.len()
                ),
            });
        }

        for rec in &manifest.tasks {
            let task =
                by_id
                    .get(rec.task_id.as_str())
                    .ok_or_else(|| BoError::VerificationFailed {
                        check: "sealed_task_missing".to_string(),
                        detail: format!("sealed task '{}' missing from catalog", rec.task_id),
                    })?;
            task.validate()?;
            if task.hashes.bundle_hash != rec.bundle_hash
                || task.hashes.hidden_hash != rec.hidden_hash
                || task.hashes.grader_hash != rec.grader_hash
            {
                return Err(BoError::SealedImmutabilityViolation {
                    task_id: rec.task_id.clone(),
                    reason: "task content or grader hash diverged from frozen seal".to_string(),
                });
            }
        }
        Ok(())
    }

    /// Ingests external JSONL task bundles, validating rights clearance and hashes.
    pub fn ingest_jsonl(&mut self, jsonl_content: &str) -> BoResult<usize> {
        let mut added = 0usize;
        for (idx, line) in jsonl_content.lines().enumerate() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let mut bundle: TaskBundle =
                serde_json::from_str(trimmed).map_err(|source| BoError::Serialization {
                    context: format!("ingest_jsonl line {}", idx + 1),
                    source,
                })?;
            if bundle.hashes.bundle_hash.is_empty() {
                bundle.finalize_hashes()?;
            }
            bundle.validate()?;
            if self.tasks.iter().any(|t| t.task_id == bundle.task_id) {
                return Err(BoError::Validation {
                    field: "task_id".to_string(),
                    message: format!("duplicate task_id '{}' during ingest", bundle.task_id),
                });
            }
            self.tasks.push(bundle);
            added += 1;
        }
        Ok(added)
    }

    /// Filters tasks by split (`"dev"`, `"held_out"`, or `"all"`) and optional domain filter.
    pub fn filter_tasks(
        &self,
        split: &str,
        domain: Option<TaskDomain>,
    ) -> BoResult<Vec<TaskBundle>> {
        let split_filter = match split {
            "all" => None,
            "dev" => Some(TaskSplit::Dev),
            "held_out" => Some(TaskSplit::HeldOut),
            other => {
                return Err(BoError::Validation {
                    field: "split".to_string(),
                    message: format!("unknown split '{other}', expected dev|held_out|all"),
                });
            }
        };
        Ok(self
            .tasks
            .iter()
            .filter(|t| split_filter.is_none_or(|s| t.split == s))
            .filter(|t| domain.is_none_or(|d| t.domain == d))
            .cloned()
            .collect())
    }
}

/// Writes JSON via a temporary sibling file and atomic rename so interrupted writes
/// never corrupt suite or evidence files.
pub fn atomic_write_json<T: serde::Serialize>(path: &Path, value: &T) -> BoResult<()> {
    let parent = path.parent().ok_or_else(|| BoError::Validation {
        field: "path".to_string(),
        message: format!("missing parent directory for {}", path.display()),
    })?;
    fs::create_dir_all(parent).map_err(|source| BoError::Io {
        context: format!("create_dir_all {}", parent.display()),
        source,
    })?;
    let tmp_name = format!(
        ".{}.tmp.{}",
        path.file_name().and_then(|n| n.to_str()).unwrap_or("file"),
        uuid::Uuid::new_v4()
    );
    let tmp_path = parent.join(tmp_name);
    let payload = serde_json::to_string_pretty(value).map_err(|source| BoError::Serialization {
        context: format!("serialize {}", path.display()),
        source,
    })?;
    fs::write(&tmp_path, payload).map_err(|source| BoError::Io {
        context: format!("write temp {}", tmp_path.display()),
        source,
    })?;
    fs::rename(&tmp_path, path).map_err(|source| {
        let _ = fs::remove_file(&tmp_path);
        BoError::Io {
            context: format!("rename {} -> {}", tmp_path.display(), path.display()),
            source,
        }
    })?;
    Ok(())
}
