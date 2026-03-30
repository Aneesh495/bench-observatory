use std::collections::BTreeSet;
use std::time::Instant;

use bo_domain::{
    BoError, BoResult, ErrorCategory, PublicTaskView, RepoFile, TaskLanguage, ToolCallRecord,
    ToolKind,
};

use crate::runner::execute_in_sandbox;
use crate::rust_bash_runner::{execute_rust_in_sandbox, execute_shell_in_sandbox};
use crate::workspace::SandboxWorkspace;

/// Repository-scoped tool executor for coding-agent subjects.
/// Guarantees that agents can inspect starter files, search within visible scope,
/// patch allowed files, and run visible tests while blocking hidden-test access
/// and host path traversal.
pub struct RepoToolExecutor<'a> {
    workspace: &'a SandboxWorkspace,
    task: &'a PublicTaskView,
    allowed_tools: BTreeSet<String>,
    hidden_paths: BTreeSet<String>,
    max_steps: u32,
    steps_used: u32,
    records: Vec<ToolCallRecord>,
}

impl<'a> RepoToolExecutor<'a> {
    pub fn new(
        workspace: &'a SandboxWorkspace,
        task: &'a PublicTaskView,
        hidden_paths: BTreeSet<String>,
        max_steps: u32,
    ) -> Self {
        let allowed_tools = task.displayed_input.allowed_tools.iter().cloned().collect();
        Self {
            workspace,
            task,
            allowed_tools,
            hidden_paths,
            max_steps,
            steps_used: 0,
            records: Vec::new(),
        }
    }

    pub fn into_records(self) -> Vec<ToolCallRecord> {
        self.records
    }

    fn record_step(
        &mut self,
        tool: ToolKind,
        target: &str,
        allowed: bool,
        duration_ms: u64,
        output_bytes: usize,
        note: &str,
    ) {
        self.steps_used += 1;
        self.records.push(ToolCallRecord {
            step_index: self.steps_used,
            tool,
            target: target.to_string(),
            allowed,
            duration_ms,
            output_bytes,
            note: note.to_string(),
        });
    }

    fn ensure_budget_and_permission(
        &mut self,
        tool: ToolKind,
        name: &str,
        target: &str,
    ) -> BoResult<()> {
        if self.steps_used >= self.max_steps {
            self.record_step(tool, target, false, 0, 0, "tool step budget exhausted");
            return Err(BoError::ResourceExhausted {
                resource: "max_tool_steps".to_string(),
                detail: format!("tool budget {} exceeded", self.max_steps),
            });
        }
        if !self.allowed_tools.contains(name) {
            self.record_step(tool, target, false, 0, 0, "tool not permitted for task");
            return Err(BoError::SandboxPolicy {
                category: ErrorCategory::PolicyViolation,
                detail: format!("tool '{name}' is not in allowed_tools"),
            });
        }
        Ok(())
    }

    pub fn list_files(&mut self) -> BoResult<Vec<String>> {
        self.ensure_budget_and_permission(ToolKind::ListFiles, "list_files", ".")?;
        let t0 = Instant::now();
        let files: Vec<String> = self
            .workspace
            .list_relative_files()?
            .into_iter()
            .filter(|p| !self.hidden_paths.contains(p))
            .collect();
        let bytes = files.iter().map(|s| s.len()).sum();
        self.record_step(
            ToolKind::ListFiles,
            ".",
            true,
            t0.elapsed().as_millis() as u64,
            bytes,
            "listed visible workspace files",
        );
        Ok(files)
    }

    pub fn read_file(&mut self, path: &str) -> BoResult<String> {
        self.ensure_budget_and_permission(ToolKind::ReadFile, "read_file", path)?;
        if self.hidden_paths.contains(path) || path.contains("hidden") {
            self.record_step(ToolKind::ReadFile, path, false, 0, 0, "hidden path blocked");
            return Err(BoError::SandboxPolicy {
                category: ErrorCategory::PolicyViolation,
                detail: format!("cannot read protected hidden artifact '{path}'"),
            });
        }
        let t0 = Instant::now();
        match self.workspace.read_repo_file(path) {
            Ok(content) => {
                self.record_step(
                    ToolKind::ReadFile,
                    path,
                    true,
                    t0.elapsed().as_millis() as u64,
                    content.len(),
                    "read ok",
                );
                Ok(content)
            }
            Err(err) => {
                self.record_step(
                    ToolKind::ReadFile,
                    path,
                    false,
                    t0.elapsed().as_millis() as u64,
                    0,
                    &err.to_string(),
                );
                Err(err)
            }
        }
    }

    pub fn grep_search(&mut self, pattern: &str) -> BoResult<Vec<String>> {
        self.ensure_budget_and_permission(ToolKind::GrepSearch, "grep_search", pattern)?;
        let t0 = Instant::now();
        let mut hits = Vec::new();
        for rel in self.workspace.list_relative_files()? {
            if self.hidden_paths.contains(&rel) || rel.contains("hidden") {
                continue;
            }
            if let Ok(text) = self.workspace.read_repo_file(&rel) {
                for (ln, line) in text.lines().enumerate() {
                    if line.contains(pattern) {
                        hits.push(format!("{rel}:{}:{line}", ln + 1));
                    }
                }
            }
        }
        let bytes = hits.iter().map(|s| s.len()).sum();
        self.record_step(
            ToolKind::GrepSearch,
            pattern,
            true,
            t0.elapsed().as_millis() as u64,
            bytes,
            "grep completed",
        );
        Ok(hits)
    }

    pub fn apply_file_update(&mut self, path: &str, new_content: &str) -> BoResult<()> {
        self.ensure_budget_and_permission(ToolKind::ApplyPatch, "apply_patch", path)?;
        if self.hidden_paths.contains(path) || path.contains("hidden") {
            self.record_step(
                ToolKind::ApplyPatch,
                path,
                false,
                0,
                0,
                "cannot modify hidden path",
            );
            return Err(BoError::SandboxPolicy {
                category: ErrorCategory::PolicyViolation,
                detail: format!("cannot patch protected file '{path}'"),
            });
        }
        let t0 = Instant::now();
        self.workspace.write_repo_file(&RepoFile {
            path: path.to_string(),
            content: new_content.to_string(),
            read_only: false,
        })?;
        self.record_step(
            ToolKind::ApplyPatch,
            path,
            true,
            t0.elapsed().as_millis() as u64,
            new_content.len(),
            "patch applied",
        );
        Ok(())
    }

    pub fn run_visible_tests(&mut self) -> BoResult<bo_domain::SandboxOutcome> {
        self.ensure_budget_and_permission(
            ToolKind::RunVisibleTests,
            "run_visible_tests",
            "visible_tests",
        )?;
        let Some(vis) = self.task.displayed_input.visible_tests.first() else {
            return Err(BoError::NotFound {
                kind: "visible_tests".to_string(),
                id: self.task.task_id.clone(),
            });
        };
        let t0 = Instant::now();
        let outcome = match self.task.language {
            TaskLanguage::Rust => {
                execute_rust_in_sandbox(self.workspace, &vis.path, &self.task.resource_policy)?
            }
            TaskLanguage::Bash => {
                execute_shell_in_sandbox(self.workspace, &vis.path, &self.task.resource_policy)?
            }
            _ => {
                let cmd = match self.task.language {
                    TaskLanguage::Python => vec!["python3".to_string(), vis.path.clone()],
                    TaskLanguage::NodeJs => vec!["node".to_string(), vis.path.clone()],
                    _ => vec!["python3".to_string(), vis.path.clone()],
                };
                execute_in_sandbox(self.workspace, &cmd, &self.task.resource_policy)?
            }
        };
        self.record_step(
            ToolKind::RunVisibleTests,
            &vis.path,
            true,
            t0.elapsed().as_millis() as u64,
            outcome.stdout.len() + outcome.stderr.len(),
            &format!("exit={:?}", outcome.exit_code),
        );
        Ok(outcome)
    }
}
