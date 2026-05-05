use bo_domain::{ToolCallRecord, ToolKind};
use serde::{Deserialize, Serialize};

use crate::agent_loop::TracebackDiagnostic;

/// Single turn inside a bounded multi-turn coding-agent trajectory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentTurnRecord {
    pub turn_index: usize,
    pub action: String,
    pub tool_calls: Vec<ToolCallRecord>,
    pub diagnostic: Option<TracebackDiagnostic>,
    pub turn_tokens: u64,
    pub visible_tests_passed: bool,
}

/// Complete bounded multi-turn trajectory used for agent replay and cost auditing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentTrajectory {
    pub task_id: String,
    pub subject_id: String,
    pub seed: u64,
    pub max_turns: usize,
    pub turns: Vec<AgentTurnRecord>,
    pub total_tool_calls: usize,
    pub blocked_tool_calls: usize,
    pub converged: bool,
}

impl AgentTrajectory {
    pub fn from_tool_trace(
        task_id: impl Into<String>,
        subject_id: impl Into<String>,
        seed: u64,
        max_turns: usize,
        trace: &[ToolCallRecord],
        passed_visible: bool,
    ) -> Self {
        let mut turns = Vec::new();
        let mut current_calls = Vec::new();
        let mut turn_idx = 1usize;

        for rec in trace {
            current_calls.push(rec.clone());
            if rec.tool == ToolKind::RunVisibleTests {
                let turn_tokens: u64 = current_calls
                    .iter()
                    .map(|c| ((c.output_bytes as f64) / 3.8).ceil() as u64 + 12)
                    .sum();
                let vis_ok = rec.note.contains("exit=Some(0)");
                turns.push(AgentTurnRecord {
                    turn_index: turn_idx,
                    action: "edit_and_test".to_string(),
                    tool_calls: std::mem::take(&mut current_calls),
                    diagnostic: None,
                    turn_tokens,
                    visible_tests_passed: vis_ok,
                });
                turn_idx += 1;
            }
        }
        if !current_calls.is_empty() {
            let turn_tokens: u64 = current_calls
                .iter()
                .map(|c| ((c.output_bytes as f64) / 3.8).ceil() as u64 + 12)
                .sum();
            turns.push(AgentTurnRecord {
                turn_index: turn_idx,
                action: "inspect_or_patch".to_string(),
                tool_calls: current_calls,
                diagnostic: None,
                turn_tokens,
                visible_tests_passed: passed_visible,
            });
        }

        let blocked = trace.iter().filter(|r| !r.allowed).count();
        Self {
            task_id: task_id.into(),
            subject_id: subject_id.into(),
            seed,
            max_turns,
            turns,
            total_tool_calls: trace.len(),
            blocked_tool_calls: blocked,
            converged: passed_visible,
        }
    }
}

/// Generates OpenAI-compatible JSON tool schemas for repo-scoped tools.
pub fn openai_repo_tool_definitions() -> serde_json::Value {
    serde_json::json!([
        {
            "type": "function",
            "function": {
                "name": "list_files",
                "description": "List visible files inside the isolated task repository.",
                "parameters": { "type": "object", "properties": {}, "additionalProperties": false }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "read_file",
                "description": "Read a visible repository file by relative path.",
                "parameters": {
                    "type": "object",
                    "required": ["path"],
                    "properties": { "path": { "type": "string" } },
                    "additionalProperties": false
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "grep_search",
                "description": "Search visible repository files for a text pattern.",
                "parameters": {
                    "type": "object",
                    "required": ["pattern"],
                    "properties": { "pattern": { "type": "string" } },
                    "additionalProperties": false
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "apply_patch",
                "description": "Replace a writable starter repository file with updated content.",
                "parameters": {
                    "type": "object",
                    "required": ["path", "content"],
                    "properties": {
                        "path": { "type": "string" },
                        "content": { "type": "string" }
                    },
                    "additionalProperties": false
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "run_visible_tests",
                "description": "Execute the visible test suite inside the sandbox.",
                "parameters": { "type": "object", "properties": {}, "additionalProperties": false }
            }
        }
    ])
}
