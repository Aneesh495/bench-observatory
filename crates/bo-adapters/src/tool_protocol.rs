use bo_domain::{ToolCallRecord, ToolKind};
use bo_sandbox::RepoToolExecutor;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Target API format when rendering tool schemas for external inference backends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderToolDialect {
    OpenAi,
    Anthropic,
    Gemini,
}

/// Canonical normalized tool call parsed from an OpenAI, Anthropic, or Gemini response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NormalizedToolCall {
    pub call_id: String,
    pub tool_name: String,
    pub arguments: Value,
}

fn tool_parameter_schema(name: &str) -> (&'static str, Value) {
    match name {
        "list_files" => (
            "List workspace files inside the isolated task sandbox.",
            json!({
                "type": "object",
                "properties": {},
                "additionalProperties": false
            }),
        ),
        "read_file" => (
            "Read a UTF-8 file relative to the sandbox workspace root.",
            json!({
                "type": "object",
                "required": ["path"],
                "properties": {
                    "path": { "type": "string", "description": "Relative workspace file path" }
                },
                "additionalProperties": false
            }),
        ),
        "grep_search" => (
            "Search non-hidden repository files for a regex pattern.",
            json!({
                "type": "object",
                "required": ["pattern"],
                "properties": {
                    "pattern": { "type": "string", "description": "Regular expression pattern" }
                },
                "additionalProperties": false
            }),
        ),
        "apply_patch" => (
            "Replace or update a writable workspace file with new full contents.",
            json!({
                "type": "object",
                "required": ["path", "content"],
                "properties": {
                    "path": { "type": "string" },
                    "content": { "type": "string" }
                },
                "additionalProperties": false
            }),
        ),
        _ => (
            "Execute visible smoke tests inside the sandbox without access to hidden specs.",
            json!({
                "type": "object",
                "properties": {},
                "additionalProperties": false
            }),
        ),
    }
}

/// Translates `allowed_tools` names into provider-specific function/tool schema arrays.
pub fn export_tool_schemas(dialect: ProviderToolDialect, allowed_tools: &[String]) -> Value {
    let entries: Vec<Value> = allowed_tools
        .iter()
        .map(|name| {
            let (desc, params) = tool_parameter_schema(name);
            match dialect {
                ProviderToolDialect::OpenAi => json!({
                    "type": "function",
                    "function": {
                        "name": name,
                        "description": desc,
                        "parameters": params
                    }
                }),
                ProviderToolDialect::Anthropic => json!({
                    "name": name,
                    "description": desc,
                    "input_schema": params
                }),
                ProviderToolDialect::Gemini => json!({
                    "name": name,
                    "description": desc,
                    "parameters": params
                }),
            }
        })
        .collect();
    if dialect == ProviderToolDialect::Gemini {
        json!([{ "functionDeclarations": entries }])
    } else {
        Value::Array(entries)
    }
}

/// Extracts normalized tool calls from an OpenAI-style `message.tool_calls` array.
pub fn parse_openai_tool_calls(message: &Value) -> Vec<NormalizedToolCall> {
    let Some(calls) = message.get("tool_calls").and_then(|v| v.as_array()) else {
        return Vec::new();
    };
    calls
        .iter()
        .filter_map(|c| {
            let call_id = c.get("id")?.as_str()?.to_string();
            let func = c.get("function")?;
            let tool_name = func.get("name")?.as_str()?.to_string();
            let raw_args = func
                .get("arguments")
                .and_then(|v| v.as_str())
                .unwrap_or("{}");
            let arguments = serde_json::from_str(raw_args).unwrap_or_else(|_| json!({}));
            Some(NormalizedToolCall {
                call_id,
                tool_name,
                arguments,
            })
        })
        .collect()
}

/// Executes a normalized tool call strictly against the isolated `RepoToolExecutor`
/// and records an immutable `ToolCallRecord` plus stringified tool result.
pub fn dispatch_tool_call(
    tools: &mut RepoToolExecutor<'_>,
    call: &NormalizedToolCall,
    allowed_tools: &[String],
    step_index: u32,
) -> (ToolCallRecord, String) {
    let t0 = std::time::Instant::now();
    let in_allowlist = allowed_tools.iter().any(|t| t == &call.tool_name);
    let target_label = call
        .arguments
        .get("path")
        .or_else(|| call.arguments.get("pattern"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    let (kind, allowed, note, response_text) = if !in_allowlist {
        (
            ToolKind::RunVisibleTests,
            false,
            format!("tool '{}' rejected by task allowlist", call.tool_name),
            json!({ "error": format!("tool '{}' not permitted", call.tool_name) }).to_string(),
        )
    } else {
        match call.tool_name.as_str() {
            "list_files" => match tools.list_files() {
                Ok(files) => (
                    ToolKind::ListFiles,
                    true,
                    format!("listed {} files", files.len()),
                    json!({ "files": files }).to_string(),
                ),
                Err(e) => (
                    ToolKind::ListFiles,
                    true,
                    format!("list_files error: {e}"),
                    json!({ "error": e.to_string() }).to_string(),
                ),
            },
            "read_file" => {
                let path = call
                    .arguments
                    .get("path")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                match tools.read_file(path) {
                    Ok(content) => (
                        ToolKind::ReadFile,
                        true,
                        format!("read {} ({} bytes)", path, content.len()),
                        json!({ "path": path, "content": content }).to_string(),
                    ),
                    Err(e) => (
                        ToolKind::ReadFile,
                        true,
                        format!("read_file error ({path}): {e}"),
                        json!({ "error": e.to_string() }).to_string(),
                    ),
                }
            }
            "grep_search" => {
                let pat = call
                    .arguments
                    .get("pattern")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                match tools.grep_search(pat) {
                    Ok(hits) => (
                        ToolKind::GrepSearch,
                        true,
                        format!("matched {} lines for '{pat}'", hits.len()),
                        json!({ "hits": hits }).to_string(),
                    ),
                    Err(e) => (
                        ToolKind::GrepSearch,
                        true,
                        format!("grep error: {e}"),
                        json!({ "error": e.to_string() }).to_string(),
                    ),
                }
            }
            "apply_patch" => {
                let path = call
                    .arguments
                    .get("path")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                let content = call
                    .arguments
                    .get("content")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                match tools.apply_file_update(path, content) {
                    Ok(()) => (
                        ToolKind::ApplyPatch,
                        true,
                        format!("updated {path} ({} bytes)", content.len()),
                        json!({ "ok": true, "path": path }).to_string(),
                    ),
                    Err(e) => (
                        ToolKind::ApplyPatch,
                        false,
                        format!("apply_patch rejected ({path}): {e}"),
                        json!({ "error": e.to_string() }).to_string(),
                    ),
                }
            }
            "run_visible_tests" => match tools.run_visible_tests() {
                Ok(out) => (
                    ToolKind::RunVisibleTests,
                    true,
                    format!(
                        "visible tests exit={:?} timeout={}",
                        out.exit_code, out.timed_out
                    ),
                    json!({
                        "exit_code": out.exit_code,
                        "timed_out": out.timed_out,
                        "stdout": out.stdout,
                        "stderr": out.stderr,
                    })
                    .to_string(),
                ),
                Err(e) => (
                    ToolKind::RunVisibleTests,
                    true,
                    format!("visible tests error: {e}"),
                    json!({ "error": e.to_string() }).to_string(),
                ),
            },
            other => (
                ToolKind::RunVisibleTests,
                false,
                format!("unsupported tool '{other}'"),
                json!({ "error": format!("unsupported tool '{other}'") }).to_string(),
            ),
        }
    };

    let output_bytes = response_text.len();
    let invocation = ToolCallRecord {
        step_index,
        tool: kind,
        target: target_label,
        allowed,
        duration_ms: t0.elapsed().as_millis() as u64,
        output_bytes,
        note,
    };
    (invocation, response_text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exports_all_three_provider_tool_dialects() {
        let allowed = vec!["read_file".to_string(), "list_files".to_string()];
        let oai = export_tool_schemas(ProviderToolDialect::OpenAi, &allowed);
        let ant = export_tool_schemas(ProviderToolDialect::Anthropic, &allowed);
        let gem = export_tool_schemas(ProviderToolDialect::Gemini, &allowed);
        assert_eq!(oai.as_array().unwrap().len(), 2);
        assert_eq!(ant[0]["input_schema"]["type"], "object");
        assert!(gem[0]["functionDeclarations"].as_array().unwrap().len() == 2);
    }

    #[test]
    fn parses_openai_tool_calls_cleanly() {
        let msg = json!({
            "tool_calls": [{
                "id": "call_1",
                "type": "function",
                "function": {
                    "name": "read_file",
                    "arguments": "{\"path\":\"src/scheduler.py\"}"
                }
            }]
        });
        let calls = parse_openai_tool_calls(&msg);
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].tool_name, "read_file");
        assert_eq!(calls[0].arguments["path"], "src/scheduler.py");
    }
}
