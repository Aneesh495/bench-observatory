use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use bo_domain::{BoError, BoResult, ExecutionRecord, GradingVerdict};
use serde::{Deserialize, Serialize};

use crate::campaign::{CampaignCheckpoint, read_jsonl};

/// Result of scanning and recovering an interrupted JSONL execution/verdict bundle.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecoveryReport {
    pub bundle_dir: String,
    pub valid_executions: usize,
    pub corrupted_execution_lines: usize,
    pub valid_verdicts: usize,
    pub corrupted_verdict_lines: usize,
    pub missing_verdict_keys: Vec<String>,
    pub checkpoint_synced: bool,
    pub notes: Vec<String>,
}

fn sanitize_jsonl_lines(path: &Path) -> BoResult<(Vec<String>, usize)> {
    if !path.exists() {
        return Ok((Vec::new(), 0));
    }
    let raw = fs::read_to_string(path).map_err(|source| BoError::Io {
        context: format!("read {}", path.display()),
        source,
    })?;
    let mut kept = Vec::new();
    let mut corrupted = 0usize;
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if serde_json::from_str::<serde_json::Value>(trimmed).is_ok() {
            kept.push(trimmed.to_string());
        } else {
            corrupted += 1;
        }
    }
    Ok((kept, corrupted))
}

/// Inspects an evidence bundle for truncated JSONL tail lines, ungraded execution
/// records, or stale checkpoints, and optionally repairs/truncates invalid tail lines.
pub fn audit_and_recover_bundle(bundle_dir: &Path, apply_repair: bool) -> BoResult<RecoveryReport> {
    let exec_path = bundle_dir.join("executions.jsonl");
    let verdict_path = bundle_dir.join("verdicts.jsonl");
    let ckpt_path = bundle_dir.join("checkpoint.json");

    let (exec_lines, corrupted_exec) = sanitize_jsonl_lines(&exec_path)?;
    let (verdict_lines, corrupted_verd) = sanitize_jsonl_lines(&verdict_path)?;

    if apply_repair && corrupted_exec > 0 {
        let content = if exec_lines.is_empty() {
            String::new()
        } else {
            format!("{}\n", exec_lines.join("\n"))
        };
        fs::write(&exec_path, content).map_err(|source| BoError::Io {
            context: format!("rewrite clean {}", exec_path.display()),
            source,
        })?;
    }
    if apply_repair && corrupted_verd > 0 {
        let content = if verdict_lines.is_empty() {
            String::new()
        } else {
            format!("{}\n", verdict_lines.join("\n"))
        };
        fs::write(&verdict_path, content).map_err(|source| BoError::Io {
            context: format!("rewrite clean {}", verdict_path.display()),
            source,
        })?;
    }

    let execs: Vec<ExecutionRecord> = if exec_path.exists() {
        read_jsonl(&exec_path).unwrap_or_default()
    } else {
        Vec::new()
    };
    let verdicts: Vec<GradingVerdict> = if verdict_path.exists() {
        read_jsonl(&verdict_path).unwrap_or_default()
    } else {
        Vec::new()
    };

    let verdict_keys: BTreeSet<String> = verdicts
        .iter()
        .map(|v| format!("{}::{}::{}", v.task_id, v.subject_id, v.seed))
        .collect();

    let mut missing = Vec::new();
    for e in &execs {
        let k = format!(
            "{}::{}::{}",
            e.submission.task_id, e.submission.subject_id, e.submission.seed
        );
        if !verdict_keys.contains(&k) {
            missing.push(k);
        }
    }

    let mut checkpoint_synced = true;
    let mut notes = Vec::new();
    if ckpt_path.exists() {
        if let Ok(raw) = fs::read_to_string(&ckpt_path) {
            if let Ok(mut ckpt) = serde_json::from_str::<CampaignCheckpoint>(&raw) {
                if ckpt.completed_keys != verdict_keys {
                    checkpoint_synced = false;
                    notes.push(format!(
                        "checkpoint key count {} differs from verified verdict count {}",
                        ckpt.completed_keys.len(),
                        verdict_keys.len()
                    ));
                    if apply_repair {
                        ckpt.completed_keys = verdict_keys.clone();
                        ckpt.updated_utc = chrono::Utc::now().to_rfc3339();
                        let pretty = serde_json::to_string_pretty(&ckpt).map_err(|source| {
                            BoError::Serialization {
                                context: "serialize reconciled checkpoint".to_string(),
                                source,
                            }
                        })?;
                        fs::write(&ckpt_path, pretty).map_err(|source| BoError::Io {
                            context: format!("write {}", ckpt_path.display()),
                            source,
                        })?;
                        checkpoint_synced = true;
                        notes.push("reconciled checkpoint.json with verified verdicts".to_string());
                    }
                }
            }
        }
    }

    if corrupted_exec > 0 || corrupted_verd > 0 {
        notes.push(format!(
            "quarantined {corrupted_exec} malformed execution lines and {corrupted_verd} malformed verdict lines"
        ));
    }

    Ok(RecoveryReport {
        bundle_dir: bundle_dir.display().to_string(),
        valid_executions: exec_lines.len(),
        corrupted_execution_lines: corrupted_exec,
        valid_verdicts: verdict_lines.len(),
        corrupted_verdict_lines: corrupted_verd,
        missing_verdict_keys: missing,
        checkpoint_synced,
        notes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::TempDir;

    #[test]
    fn truncates_corrupted_jsonl_tail_and_preserves_valid_records() {
        let tmp = TempDir::new().unwrap();
        let exec_path = tmp.path().join("executions.jsonl");
        let mut f = fs::File::create(&exec_path).unwrap();
        writeln!(f, "{{\"ok\": 1}}").unwrap();
        write!(f, "{{\"truncated\": ").unwrap();

        let pre = audit_and_recover_bundle(tmp.path(), false).unwrap();
        assert_eq!(pre.valid_executions, 1);
        assert_eq!(pre.corrupted_execution_lines, 1);

        let fixed = audit_and_recover_bundle(tmp.path(), true).unwrap();
        assert_eq!(fixed.valid_executions, 1);
        assert_eq!(fixed.corrupted_execution_lines, 1);

        let post = audit_and_recover_bundle(tmp.path(), false).unwrap();
        assert_eq!(post.corrupted_execution_lines, 0);
        assert_eq!(post.valid_executions, 1);
    }
}
