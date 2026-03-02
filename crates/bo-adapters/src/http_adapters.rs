use std::process::Command;
use std::time::{Duration, Instant};

use bo_domain::{
    BackendKind, BoError, BoResult, ErrorCategory, FinishReason, ModelSubjectConfig, PublicTaskView,
};
use serde_json::{Value, json};

use crate::receipt::estimate_tokens;

/// Normalized response from a live HTTP or subprocess CLI model backend.
#[derive(Debug, Clone)]
pub struct AdapterCallOutput {
    pub raw_text: String,
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
    pub cached_tokens: u64,
    pub wall_time_ms: u64,
    pub finish_reason: FinishReason,
    pub retry_count: u32,
}

fn build_prompt_text(task: &PublicTaskView) -> String {
    let mut buf = format!(
        "# Task {}\n{}\n\n{}",
        task.task_id, task.displayed_input.title, task.displayed_input.prompt
    );
    for doc in &task.displayed_input.source_documents {
        buf.push_str(&format!(
            "\n\n[Document {} | {}]\n{}",
            doc.doc_id, doc.published_utc, doc.body
        ));
    }
    for file in &task.displayed_input.starter_files {
        buf.push_str(&format!("\n\n[File {}]\n{}", file.path, file.content));
    }
    if let Some(sch) = &task.displayed_input.output_schema {
        buf.push_str(&format!("\n\n[JSON Schema]\n{sch}"));
    }
    buf
}

fn read_optional_bearer(subject: &ModelSubjectConfig) -> BoResult<Option<String>> {
    let Some(env_name) = &subject.api_key_env else {
        return Ok(None);
    };
    if env_name.trim().is_empty() {
        return Ok(None);
    }
    match std::env::var(env_name) {
        Ok(val) if !val.trim().is_empty() => Ok(Some(val)),
        _ => Err(BoError::Adapter {
            adapter: subject.subject_id.clone(),
            category: ErrorCategory::AdapterError,
            detail: format!("required credential env var '{env_name}' is not set"),
        }),
    }
}

/// Calls an OpenAI-compatible `/v1/chat/completions`, Anthropic `/v1/messages`,
/// Gemini `generateContent`, or local subprocess CLI model endpoint.
pub fn call_external_backend(
    subject: &ModelSubjectConfig,
    task: &PublicTaskView,
    seed: u64,
) -> BoResult<AdapterCallOutput> {
    let prompt_text = build_prompt_text(task);
    match subject.backend {
        BackendKind::OpenAiCompat => call_openai_compat(subject, &prompt_text, seed),
        BackendKind::AnthropicCompat => call_anthropic_compat(subject, &prompt_text),
        BackendKind::GeminiCompat => call_gemini_compat(subject, &prompt_text, seed),
        BackendKind::SubprocessCli => call_subprocess_cli(subject, &prompt_text),
        other => Err(BoError::Adapter {
            adapter: subject.subject_id.clone(),
            category: ErrorCategory::AdapterError,
            detail: format!("backend {other:?} is not an external transport"),
        }),
    }
}

fn call_openai_compat(
    subject: &ModelSubjectConfig,
    prompt_text: &str,
    seed: u64,
) -> BoResult<AdapterCallOutput> {
    let url = subject
        .endpoint_url
        .as_deref()
        .ok_or_else(|| BoError::Validation {
            field: "endpoint_url".to_string(),
            message: "openai_compat requires endpoint_url".to_string(),
        })?;
    let bearer = read_optional_bearer(subject)?;
    let body = json!({
        "model": subject.model_version,
        "messages": [
            {"role": "system", "content": "You are a precise software engineering and analysis assistant."},
            {"role": "user", "content": prompt_text}
        ],
        "temperature": subject.temperature,
        "top_p": subject.top_p,
        "max_tokens": subject.max_tokens,
        "seed": seed
    });

    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_millis(30_000))
        .build();
    let mut retries = 0u32;
    let started = Instant::now();
    loop {
        let mut req = agent.post(url).set("Content-Type", "application/json");
        if let Some(tok) = &bearer {
            req = req.set("Authorization", &format!("Bearer {tok}"));
        }
        match req.send_json(&body) {
            Ok(resp) => {
                let json_val: Value = resp.into_json().map_err(|e| BoError::Adapter {
                    adapter: subject.subject_id.clone(),
                    category: ErrorCategory::SchemaMismatch,
                    detail: format!("invalid JSON from openai_compat endpoint: {e}"),
                })?;
                let content = json_val["choices"][0]["message"]["content"]
                    .as_str()
                    .unwrap_or("")
                    .to_string();
                let finish_str = json_val["choices"][0]["finish_reason"]
                    .as_str()
                    .unwrap_or("stop");
                let finish_reason = match finish_str {
                    "length" => FinishReason::Length,
                    "content_filter" | "refusal" => FinishReason::Refusal,
                    "tool_calls" => FinishReason::ToolCalls,
                    _ => FinishReason::Stop,
                };
                let prompt_tokens = json_val["usage"]["prompt_tokens"]
                    .as_u64()
                    .unwrap_or_else(|| estimate_tokens(prompt_text));
                let completion_tokens = json_val["usage"]["completion_tokens"]
                    .as_u64()
                    .unwrap_or_else(|| estimate_tokens(&content));
                let cached_tokens = json_val["usage"]["prompt_tokens_details"]["cached_tokens"]
                    .as_u64()
                    .unwrap_or(0);
                return Ok(AdapterCallOutput {
                    raw_text: content,
                    prompt_tokens,
                    completion_tokens,
                    cached_tokens,
                    wall_time_ms: started.elapsed().as_millis() as u64,
                    finish_reason,
                    retry_count: retries,
                });
            }
            Err(ureq::Error::Status(code, _)) if (code == 429 || code >= 500) && retries < 2 => {
                retries += 1;
                std::thread::sleep(Duration::from_millis(50 * retries as u64));
            }
            Err(err) => {
                return Err(BoError::Adapter {
                    adapter: subject.subject_id.clone(),
                    category: ErrorCategory::AdapterError,
                    detail: format!("openai_compat request failed: {err}"),
                });
            }
        }
    }
}

fn call_anthropic_compat(
    subject: &ModelSubjectConfig,
    prompt_text: &str,
) -> BoResult<AdapterCallOutput> {
    let url = subject
        .endpoint_url
        .as_deref()
        .ok_or_else(|| BoError::Validation {
            field: "endpoint_url".to_string(),
            message: "anthropic_compat requires endpoint_url".to_string(),
        })?;
    let api_key = read_optional_bearer(subject)?.ok_or_else(|| BoError::Adapter {
        adapter: subject.subject_id.clone(),
        category: ErrorCategory::AdapterError,
        detail: "anthropic_compat requires api_key_env".to_string(),
    })?;
    let body = json!({
        "model": subject.model_version,
        "max_tokens": subject.max_tokens,
        "temperature": subject.temperature,
        "messages": [{"role": "user", "content": prompt_text}]
    });
    let started = Instant::now();
    let resp = ureq::post(url)
        .timeout(Duration::from_millis(30_000))
        .set("Content-Type", "application/json")
        .set("x-api-key", &api_key)
        .set("anthropic-version", "2023-06-01")
        .send_json(&body)
        .map_err(|e| BoError::Adapter {
            adapter: subject.subject_id.clone(),
            category: ErrorCategory::AdapterError,
            detail: format!("anthropic_compat failed: {e}"),
        })?;
    let v: Value = resp.into_json().map_err(|e| BoError::Adapter {
        adapter: subject.subject_id.clone(),
        category: ErrorCategory::SchemaMismatch,
        detail: format!("invalid anthropic JSON: {e}"),
    })?;
    let text = v["content"][0]["text"].as_str().unwrap_or("").to_string();
    let pt = v["usage"]["input_tokens"]
        .as_u64()
        .unwrap_or_else(|| estimate_tokens(prompt_text));
    let ct = v["usage"]["output_tokens"]
        .as_u64()
        .unwrap_or_else(|| estimate_tokens(&text));
    Ok(AdapterCallOutput {
        raw_text: text,
        prompt_tokens: pt,
        completion_tokens: ct,
        cached_tokens: 0,
        wall_time_ms: started.elapsed().as_millis() as u64,
        finish_reason: FinishReason::Stop,
        retry_count: 0,
    })
}

fn call_gemini_compat(
    subject: &ModelSubjectConfig,
    prompt_text: &str,
    seed: u64,
) -> BoResult<AdapterCallOutput> {
    let url = subject
        .endpoint_url
        .as_deref()
        .ok_or_else(|| BoError::Validation {
            field: "endpoint_url".to_string(),
            message: "gemini_compat requires endpoint_url".to_string(),
        })?;
    let api_key = read_optional_bearer(subject)?;
    let full_url = match api_key {
        Some(k) if !url.contains("key=") => {
            let sep = if url.contains('?') { '&' } else { '?' };
            format!("{url}{sep}key={k}")
        }
        _ => url.to_string(),
    };
    let body = json!({
        "contents": [{"parts": [{"text": prompt_text}]}],
        "generationConfig": {
            "temperature": subject.temperature,
            "topP": subject.top_p,
            "maxOutputTokens": subject.max_tokens,
            "seed": (seed % (i32::MAX as u64))
        }
    });
    let started = Instant::now();
    let resp = ureq::post(&full_url)
        .timeout(Duration::from_millis(30_000))
        .set("Content-Type", "application/json")
        .send_json(&body)
        .map_err(|e| BoError::Adapter {
            adapter: subject.subject_id.clone(),
            category: ErrorCategory::AdapterError,
            detail: format!("gemini_compat failed: {e}"),
        })?;
    let v: Value = resp.into_json().map_err(|e| BoError::Adapter {
        adapter: subject.subject_id.clone(),
        category: ErrorCategory::SchemaMismatch,
        detail: format!("invalid gemini JSON: {e}"),
    })?;
    let text = v["candidates"][0]["content"]["parts"][0]["text"]
        .as_str()
        .unwrap_or("")
        .to_string();
    let pt = v["usageMetadata"]["promptTokenCount"]
        .as_u64()
        .unwrap_or_else(|| estimate_tokens(prompt_text));
    let ct = v["usageMetadata"]["candidatesTokenCount"]
        .as_u64()
        .unwrap_or_else(|| estimate_tokens(&text));
    Ok(AdapterCallOutput {
        raw_text: text,
        prompt_tokens: pt,
        completion_tokens: ct,
        cached_tokens: 0,
        wall_time_ms: started.elapsed().as_millis() as u64,
        finish_reason: FinishReason::Stop,
        retry_count: 0,
    })
}

fn call_subprocess_cli(
    subject: &ModelSubjectConfig,
    prompt_text: &str,
) -> BoResult<AdapterCallOutput> {
    let args = subject
        .cli_command
        .as_ref()
        .filter(|v| !v.is_empty())
        .ok_or_else(|| BoError::Validation {
            field: "cli_command".to_string(),
            message: "subprocess_cli requires non-empty cli_command".to_string(),
        })?;
    let started = Instant::now();
    let out = Command::new(&args[0])
        .args(&args[1..])
        .arg(prompt_text)
        .output()
        .map_err(|source| BoError::Io {
            context: format!("spawn subprocess_cli '{}'", args[0]),
            source,
        })?;
    if !out.status.success() {
        return Err(BoError::Adapter {
            adapter: subject.subject_id.clone(),
            category: ErrorCategory::AdapterError,
            detail: String::from_utf8_lossy(&out.stderr).to_string(),
        });
    }
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    Ok(AdapterCallOutput {
        prompt_tokens: estimate_tokens(prompt_text),
        completion_tokens: estimate_tokens(&text),
        cached_tokens: 0,
        wall_time_ms: started.elapsed().as_millis() as u64,
        finish_reason: FinishReason::Stop,
        retry_count: 0,
        raw_text: text,
    })
}
