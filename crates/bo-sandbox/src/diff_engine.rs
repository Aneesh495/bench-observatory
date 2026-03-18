use std::collections::BTreeMap;

use bo_domain::{BoError, BoResult, ErrorCategory, RepoFile, validate_relative_repo_path};
use serde::{Deserialize, Serialize};

/// Single hunk inside a parsed unified diff (`@@ -old_start,old_len +new_start,new_len @@`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffHunk {
    pub old_start: usize,
    pub old_count: usize,
    pub new_start: usize,
    pub new_count: usize,
    pub lines: Vec<DiffLine>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DiffLine {
    Context(String),
    Remove(String),
    Add(String),
}

/// All hunks targeting a single repository file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FilePatch {
    pub old_path: Option<String>,
    pub new_path: String,
    pub hunks: Vec<DiffHunk>,
}

/// Summary of line-level changes produced by applying or comparing files.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffMetrics {
    pub files_modified: usize,
    pub lines_added: usize,
    pub lines_removed: usize,
    pub hunks_applied: usize,
}

/// Parses a standard multi-file unified diff string into structured `FilePatch` entries,
/// rejecting path traversals and malformed hunk headers.
pub fn parse_unified_diff(patch_text: &str) -> BoResult<Vec<FilePatch>> {
    let lines: Vec<&str> = patch_text.lines().collect();
    let mut patches = Vec::new();
    let mut i = 0usize;

    while i < lines.len() {
        let line = lines[i];
        if let Some(old_stripped) = line.strip_prefix("--- ") {
            let old_raw = old_stripped.trim();
            let old_path = strip_diff_prefix(old_raw);
            i += 1;
            let Some(new_stripped) = lines.get(i).and_then(|l| l.strip_prefix("+++ ")) else {
                return Err(BoError::Validation {
                    field: "unified_diff".to_string(),
                    message: format!("expected '+++' header after '--- {old_raw}'"),
                });
            };
            let new_raw = new_stripped.trim();
            let new_path = strip_diff_prefix(new_raw).ok_or_else(|| BoError::Validation {
                field: "unified_diff".to_string(),
                message: "missing destination path in '+++' header".to_string(),
            })?;
            validate_relative_repo_path(&new_path)?;
            i += 1;

            let mut hunks = Vec::new();
            while i < lines.len()
                && !lines[i].starts_with("--- ")
                && !lines[i].starts_with("diff --git ")
            {
                if lines[i].starts_with("@@ ") {
                    let (old_start, old_count, new_start, new_count) = parse_hunk_header(lines[i])?;
                    i += 1;
                    let mut hunk_lines = Vec::new();
                    while i < lines.len()
                        && !lines[i].starts_with("@@ ")
                        && !lines[i].starts_with("--- ")
                        && !lines[i].starts_with("diff --git ")
                    {
                        let hl = lines[i];
                        if let Some(rest) = hl.strip_prefix(' ') {
                            hunk_lines.push(DiffLine::Context(rest.to_string()));
                        } else if let Some(rest) = hl.strip_prefix('-') {
                            hunk_lines.push(DiffLine::Remove(rest.to_string()));
                        } else if let Some(rest) = hl.strip_prefix('+') {
                            hunk_lines.push(DiffLine::Add(rest.to_string()));
                        } else if hl.starts_with("\\ No newline") {
                            // Standard git diff trailer; ignore cleanly.
                        } else if hl.is_empty() {
                            hunk_lines.push(DiffLine::Context(String::new()));
                        } else {
                            break;
                        }
                        i += 1;
                    }
                    hunks.push(DiffHunk {
                        old_start,
                        old_count,
                        new_start,
                        new_count,
                        lines: hunk_lines,
                    });
                } else {
                    i += 1;
                }
            }
            patches.push(FilePatch {
                old_path,
                new_path,
                hunks,
            });
        } else {
            i += 1;
        }
    }
    Ok(patches)
}

fn strip_diff_prefix(raw: &str) -> Option<String> {
    let trimmed = raw.split('\t').next().unwrap_or(raw).trim();
    if trimmed == "/dev/null" {
        return None;
    }
    let clean = trimmed
        .strip_prefix("a/")
        .or_else(|| trimmed.strip_prefix("b/"))
        .unwrap_or(trimmed);
    Some(clean.to_string())
}

fn parse_hunk_header(header: &str) -> BoResult<(usize, usize, usize, usize)> {
    let inner = header
        .strip_prefix("@@ ")
        .and_then(|s| s.split(" @@").next())
        .ok_or_else(|| BoError::Validation {
            field: "hunk_header".to_string(),
            message: format!("malformed hunk header '{header}'"),
        })?;
    let parts: Vec<&str> = inner.split_whitespace().collect();
    if parts.len() != 2 {
        return Err(BoError::Validation {
            field: "hunk_header".to_string(),
            message: format!("expected '-old +new' in '{header}'"),
        });
    }
    let (os, oc) = parse_range(parts[0].trim_start_matches('-'))?;
    let (ns, nc) = parse_range(parts[1].trim_start_matches('+'))?;
    Ok((os, oc, ns, nc))
}

fn parse_range(spec: &str) -> BoResult<(usize, usize)> {
    if let Some((a, b)) = spec.split_once(',') {
        let start = a.parse::<usize>().map_err(|_| BoError::Validation {
            field: "hunk_range".to_string(),
            message: format!("invalid start line '{a}'"),
        })?;
        let count = b.parse::<usize>().map_err(|_| BoError::Validation {
            field: "hunk_range".to_string(),
            message: format!("invalid count '{b}'"),
        })?;
        Ok((start, count))
    } else {
        let start = spec.parse::<usize>().map_err(|_| BoError::Validation {
            field: "hunk_range".to_string(),
            message: format!("invalid line '{spec}'"),
        })?;
        Ok((start, 1))
    }
}

/// Applies parsed `FilePatch` hunks against an in-memory repository file map,
/// supporting exact anchor placement and bounded fuzzy line offset search.
pub fn apply_file_patches(
    base_files: &[RepoFile],
    patches: &[FilePatch],
) -> BoResult<(Vec<RepoFile>, DiffMetrics)> {
    let mut map: BTreeMap<String, RepoFile> = base_files
        .iter()
        .map(|f| (f.path.clone(), f.clone()))
        .collect();
    let mut metrics = DiffMetrics {
        files_modified: 0,
        lines_added: 0,
        lines_removed: 0,
        hunks_applied: 0,
    };

    for patch in patches {
        validate_relative_repo_path(&patch.new_path)?;
        let existing = map.get(&patch.new_path);
        if existing.is_some_and(|f| f.read_only) {
            return Err(BoError::SandboxPolicy {
                category: ErrorCategory::PolicyViolation,
                detail: format!("cannot patch read-only file '{}'", patch.new_path),
            });
        }
        let mut lines: Vec<String> = existing
            .map(|f| f.content.lines().map(ToString::to_string).collect())
            .unwrap_or_default();

        let mut line_offset: isize = 0;
        for hunk in &patch.hunks {
            let expected_ctx: Vec<&str> = hunk
                .lines
                .iter()
                .filter_map(|dl| match dl {
                    DiffLine::Context(s) | DiffLine::Remove(s) => Some(s.as_str()),
                    DiffLine::Add(_) => None,
                })
                .collect();

            let anchor_hint =
                ((hunk.old_start.saturating_sub(1)) as isize + line_offset).max(0) as usize;
            let pos = find_hunk_anchor(&lines, &expected_ctx, anchor_hint).ok_or_else(|| {
                BoError::Validation {
                    field: "diff_hunk".to_string(),
                    message: format!(
                        "hunk context did not match '{}' near line {}",
                        patch.new_path, hunk.old_start
                    ),
                }
            })?;

            let mut replacement = Vec::new();
            for dl in &hunk.lines {
                match dl {
                    DiffLine::Context(s) => replacement.push(s.clone()),
                    DiffLine::Add(s) => {
                        metrics.lines_added += 1;
                        replacement.push(s.clone());
                    }
                    DiffLine::Remove(_) => {
                        metrics.lines_removed += 1;
                    }
                }
            }
            let remove_len = expected_ctx.len();
            lines.splice(pos..(pos + remove_len), replacement.iter().cloned());
            line_offset += replacement.len() as isize - remove_len as isize;
            metrics.hunks_applied += 1;
        }

        let mut new_content = lines.join("\n");
        if !new_content.is_empty() {
            new_content.push('\n');
        }
        map.insert(
            patch.new_path.clone(),
            RepoFile {
                path: patch.new_path.clone(),
                content: new_content,
                read_only: false,
            },
        );
        metrics.files_modified += 1;
    }

    Ok((map.into_values().collect(), metrics))
}

fn find_hunk_anchor(lines: &[String], expected: &[&str], hint: usize) -> Option<usize> {
    if expected.is_empty() {
        return Some(hint.min(lines.len()));
    }
    if lines.len() < expected.len() {
        return None;
    }
    let max_pos = lines.len() - expected.len();
    let clamped_hint = hint.min(max_pos);
    // Search outwards from `clamped_hint` up to +/- 32 lines.
    for delta in 0..=32usize {
        if clamped_hint + delta <= max_pos
            && slice_matches(&lines[clamped_hint + delta..], expected)
        {
            return Some(clamped_hint + delta);
        }
        if delta > 0
            && clamped_hint >= delta
            && slice_matches(&lines[clamped_hint - delta..], expected)
        {
            return Some(clamped_hint - delta);
        }
    }
    // Fallback full scan
    (0..=max_pos).find(|&pos| slice_matches(&lines[pos..], expected))
}

fn slice_matches(haystack: &[String], needle: &[&str]) -> bool {
    haystack.len() >= needle.len()
        && haystack
            .iter()
            .zip(needle.iter())
            .all(|(h, n)| h.as_str() == *n)
}

/// Generates a compact line-level unified diff between two versions of a file.
pub fn render_line_diff(path: &str, before: &str, after: &str) -> String {
    let old_lines: Vec<&str> = before.lines().collect();
    let new_lines: Vec<&str> = after.lines().collect();
    let mut out = format!("--- a/{path}\n+++ b/{path}\n");
    if old_lines == new_lines {
        return out;
    }
    out.push_str(&format!(
        "@@ -1,{} +1,{} @@\n",
        old_lines.len(),
        new_lines.len()
    ));
    let max_prefix = old_lines
        .iter()
        .zip(new_lines.iter())
        .take_while(|(a, b)| a == b)
        .count();
    let mut max_suffix = 0usize;
    while max_suffix < (old_lines.len() - max_prefix)
        && max_suffix < (new_lines.len() - max_prefix)
        && old_lines[old_lines.len() - 1 - max_suffix]
            == new_lines[new_lines.len() - 1 - max_suffix]
    {
        max_suffix += 1;
    }

    for line in &old_lines[..max_prefix] {
        out.push_str(&format!(" {line}\n"));
    }
    for line in &old_lines[max_prefix..(old_lines.len() - max_suffix)] {
        out.push_str(&format!("-{line}\n"));
    }
    for line in &new_lines[max_prefix..(new_lines.len() - max_suffix)] {
        out.push_str(&format!("+{line}\n"));
    }
    for line in &old_lines[(old_lines.len() - max_suffix)..] {
        out.push_str(&format!(" {line}\n"));
    }
    out
}
