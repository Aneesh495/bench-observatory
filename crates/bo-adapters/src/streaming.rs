use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Accumulated SSE stream output and token-level timing telemetry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreamAssemblyResult {
    pub assembled_text: String,
    pub finish_reason: String,
    pub ttft_ms: u64,
    pub total_stream_ms: u64,
    pub mean_tpot_ms: f64,
    pub chunk_count: usize,
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
}

/// Event dialect supported by the SSE stream parser.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StreamDialect {
    OpenAiChatCompletions,
    AnthropicMessages,
    GeminiGenerateContent,
}

/// Incremental SSE frame accumulator tracking TTFT, TPOT, and finish reasons.
#[derive(Debug, Clone)]
pub struct SseStreamAccumulator {
    dialect: StreamDialect,
    text_buf: String,
    finish_reason: Option<String>,
    first_token_at_ms: Option<u64>,
    token_timestamps_ms: Vec<u64>,
    prompt_tokens: u64,
    completion_tokens: u64,
    chunk_count: usize,
}

impl SseStreamAccumulator {
    pub fn new(dialect: StreamDialect) -> Self {
        Self {
            dialect,
            text_buf: String::new(),
            finish_reason: None,
            first_token_at_ms: None,
            token_timestamps_ms: Vec::new(),
            prompt_tokens: 0,
            completion_tokens: 0,
            chunk_count: 0,
        }
    }

    /// Processes a single raw `data: ...` payload (without the leading `data:` prefix)
    /// along with elapsed milliseconds since request start.
    pub fn push_data_frame(&mut self, data_line: &str, elapsed_ms: u64) -> Result<bool, String> {
        let trimmed = data_line.trim();
        if trimmed.is_empty() {
            return Ok(false);
        }
        if trimmed == "[DONE]" {
            self.finish_reason.get_or_insert_with(|| "stop".to_string());
            return Ok(true);
        }

        let payload: Value =
            serde_json::from_str(trimmed).map_err(|e| format!("invalid SSE JSON frame: {e}"))?;
        self.chunk_count += 1;

        match self.dialect {
            StreamDialect::OpenAiChatCompletions => self.handle_openai(&payload, elapsed_ms),
            StreamDialect::AnthropicMessages => self.handle_anthropic(&payload, elapsed_ms),
            StreamDialect::GeminiGenerateContent => self.handle_gemini(&payload, elapsed_ms),
        }
        Ok(false)
    }

    fn record_delta(&mut self, delta: &str, elapsed_ms: u64) {
        if delta.is_empty() {
            return;
        }
        if self.first_token_at_ms.is_none() {
            self.first_token_at_ms = Some(elapsed_ms);
        }
        self.token_timestamps_ms.push(elapsed_ms);
        self.text_buf.push_str(delta);
    }

    fn handle_openai(&mut self, val: &Value, elapsed_ms: u64) {
        if let Some(usage) = val.get("usage") {
            if let Some(pt) = usage.get("prompt_tokens").and_then(|x| x.as_u64()) {
                self.prompt_tokens = pt;
            }
            if let Some(ct) = usage.get("completion_tokens").and_then(|x| x.as_u64()) {
                self.completion_tokens = ct;
            }
        }
        if let Some(choice) = val
            .get("choices")
            .and_then(|c| c.as_array())
            .and_then(|a| a.first())
        {
            if let Some(delta) = choice
                .get("delta")
                .and_then(|d| d.get("content"))
                .and_then(|s| s.as_str())
            {
                self.record_delta(delta, elapsed_ms);
            }
            if let Some(fr) = choice.get("finish_reason").and_then(|f| f.as_str()) {
                if !fr.is_empty() {
                    self.finish_reason = Some(fr.to_string());
                }
            }
        }
    }

    fn handle_anthropic(&mut self, val: &Value, elapsed_ms: u64) {
        let kind = val.get("type").and_then(|s| s.as_str()).unwrap_or("");
        match kind {
            "message_start" => {
                if let Some(pt) = val
                    .pointer("/message/usage/input_tokens")
                    .and_then(|x| x.as_u64())
                {
                    self.prompt_tokens = pt;
                }
            }
            "content_block_delta" => {
                if let Some(txt) = val.pointer("/delta/text").and_then(|s| s.as_str()) {
                    self.record_delta(txt, elapsed_ms);
                }
            }
            "message_delta" => {
                if let Some(sr) = val.pointer("/delta/stop_reason").and_then(|s| s.as_str()) {
                    self.finish_reason = Some(sr.to_string());
                }
                if let Some(ct) = val.pointer("/usage/output_tokens").and_then(|x| x.as_u64()) {
                    self.completion_tokens = ct;
                }
            }
            _ => {}
        }
    }

    fn handle_gemini(&mut self, val: &Value, elapsed_ms: u64) {
        if let Some(pt) = val
            .pointer("/usageMetadata/promptTokenCount")
            .and_then(|x| x.as_u64())
        {
            self.prompt_tokens = pt;
        }
        if let Some(ct) = val
            .pointer("/usageMetadata/candidatesTokenCount")
            .and_then(|x| x.as_u64())
        {
            self.completion_tokens = ct;
        }
        if let Some(parts) = val
            .pointer("/candidates/0/content/parts")
            .and_then(|p| p.as_array())
        {
            for part in parts {
                if let Some(txt) = part.get("text").and_then(|s| s.as_str()) {
                    self.record_delta(txt, elapsed_ms);
                }
            }
        }
        if let Some(fr) = val
            .pointer("/candidates/0/finishReason")
            .and_then(|s| s.as_str())
        {
            self.finish_reason = Some(fr.to_lowercase());
        }
    }

    /// Finalizes assembled text and latency percentiles from recorded frames.
    pub fn finalize(self, total_stream_ms: u64) -> StreamAssemblyResult {
        let ttft_ms = self.first_token_at_ms.unwrap_or(total_stream_ms);
        let effective_completion = if self.completion_tokens > 0 {
            self.completion_tokens
        } else {
            ((self.text_buf.len() as f64) / 4.0).ceil().max(1.0) as u64
        };
        let tail_ms = total_stream_ms.saturating_sub(ttft_ms);
        let mean_tpot_ms = if effective_completion > 1 {
            tail_ms as f64 / (effective_completion - 1) as f64
        } else {
            0.0
        };
        StreamAssemblyResult {
            assembled_text: self.text_buf,
            finish_reason: self.finish_reason.unwrap_or_else(|| "stop".to_string()),
            ttft_ms,
            total_stream_ms,
            mean_tpot_ms,
            chunk_count: self.chunk_count,
            prompt_tokens: self.prompt_tokens,
            completion_tokens: effective_completion,
        }
    }
}

/// Parses a complete raw SSE transcript `(elapsed_ms, raw_line)` sequence into an assembly summary.
pub fn parse_sse_transcript(
    dialect: StreamDialect,
    frames: &[(u64, &str)],
    total_stream_ms: u64,
) -> Result<StreamAssemblyResult, String> {
    let mut acc = SseStreamAccumulator::new(dialect);
    for (elapsed_ms, line) in frames {
        let trimmed = line.trim();
        if let Some(payload) = trimmed.strip_prefix("data:") {
            let done = acc.push_data_frame(payload, *elapsed_ms)?;
            if done {
                break;
            }
        }
    }
    Ok(acc.finalize(total_stream_ms))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_openai_sse_stream_and_computes_ttft_tpot() {
        let frames = vec![
            (
                35,
                r#"data: {"choices":[{"delta":{"content":"def f():\n"}}]}"#,
            ),
            (
                80,
                r#"data: {"choices":[{"delta":{"content":"  return 1"},"finish_reason":"stop"}],"usage":{"prompt_tokens":20,"completion_tokens":6}}"#,
            ),
            (82, "data: [DONE]"),
        ];
        let res = parse_sse_transcript(StreamDialect::OpenAiChatCompletions, &frames, 85).unwrap();
        assert_eq!(res.assembled_text, "def f():\n  return 1");
        assert_eq!(res.ttft_ms, 35);
        assert_eq!(res.prompt_tokens, 20);
        assert_eq!(res.completion_tokens, 6);
        assert!((res.mean_tpot_ms - 10.0).abs() < 1e-6);
    }

    #[test]
    fn parses_anthropic_sse_stream_deltas() {
        let frames = vec![
            (
                10,
                r#"data: {"type":"message_start","message":{"usage":{"input_tokens":50}}}"#,
            ),
            (
                40,
                r#"data: {"type":"content_block_delta","delta":{"text":"hello "}}"#,
            ),
            (
                70,
                r#"data: {"type":"content_block_delta","delta":{"text":"world"}}"#,
            ),
            (
                90,
                r#"data: {"type":"message_delta","delta":{"stop_reason":"end_turn"},"usage":{"output_tokens":3}}"#,
            ),
        ];
        let res = parse_sse_transcript(StreamDialect::AnthropicMessages, &frames, 95).unwrap();
        assert_eq!(res.assembled_text, "hello world");
        assert_eq!(res.finish_reason, "end_turn");
        assert_eq!(res.prompt_tokens, 50);
        assert_eq!(res.completion_tokens, 3);
    }
}
