use std::collections::BTreeMap;

use bo_domain::{BackendKind, ModelSubjectConfig, PricingSchedule};
use serde::{Deserialize, Serialize};

/// Token composition breakdown separating natural prose, code punctuation/symbols,
/// and structured formatting characters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TokenBreakdown {
    pub total_estimated_tokens: u64,
    pub prose_tokens: u64,
    pub code_symbol_tokens: u64,
    pub whitespace_runs: u64,
    pub byte_len: usize,
}

/// Estimates subword token count accurately across mixed prose, source code, and JSON.
pub fn profile_text_tokens(text: &str) -> TokenBreakdown {
    if text.is_empty() {
        return TokenBreakdown {
            total_estimated_tokens: 0,
            prose_tokens: 0,
            code_symbol_tokens: 0,
            whitespace_runs: 0,
            byte_len: 0,
        };
    }

    let mut prose_chars = 0usize;
    let mut symbol_chars = 0usize;
    let mut ws_runs = 0u64;
    let mut in_ws = false;

    for ch in text.chars() {
        if ch.is_whitespace() {
            if !in_ws {
                ws_runs += 1;
                in_ws = true;
            }
        } else {
            in_ws = false;
            if ch.is_ascii_alphanumeric() {
                prose_chars += 1;
            } else {
                symbol_chars += 1;
            }
        }
    }

    let prose_tokens = (prose_chars as f64 / 4.1).ceil() as u64;
    let code_symbol_tokens = (symbol_chars as f64 / 2.2).ceil() as u64;
    let total = (prose_tokens + code_symbol_tokens).max(1);
    TokenBreakdown {
        total_estimated_tokens: total,
        prose_tokens,
        code_symbol_tokens,
        whitespace_runs: ws_runs,
        byte_len: text.len(),
    }
}

/// Built-in reference pricing & capability presets for authorized offline/local
/// and external model endpoints.
pub fn reference_model_presets() -> Vec<ModelSubjectConfig> {
    vec![
        ModelSubjectConfig {
            subject_id: "local-synth-beam".to_string(),
            display_name: "Local Synth Beam v1.2".to_string(),
            model_version: "1.2.0".to_string(),
            backend: BackendKind::LocalSynthBeam,
            endpoint_url: None,
            api_key_env: None,
            cli_command: None,
            temperature: 0.2,
            top_p: 0.95,
            max_tokens: 4096,
            max_tool_steps: 16,
            authorized: true,
            pricing: Some(PricingSchedule {
                input_per_million_usd: 0.40,
                output_per_million_usd: 1.20,
                cached_input_per_million_usd: 0.10,
            }),
            extra_params: BTreeMap::new(),
        },
        ModelSubjectConfig {
            subject_id: "local-synth-fast".to_string(),
            display_name: "Local Synth Fast v1.0".to_string(),
            model_version: "1.0.0".to_string(),
            backend: BackendKind::LocalSynthFast,
            endpoint_url: None,
            api_key_env: None,
            cli_command: None,
            temperature: 0.4,
            top_p: 0.95,
            max_tokens: 2048,
            max_tool_steps: 8,
            authorized: true,
            pricing: Some(PricingSchedule {
                input_per_million_usd: 0.15,
                output_per_million_usd: 0.45,
                cached_input_per_million_usd: 0.05,
            }),
            extra_params: BTreeMap::new(),
        },
        ModelSubjectConfig {
            subject_id: "local-retrieval-pro".to_string(),
            display_name: "Local Retrieval Pro v1.1".to_string(),
            model_version: "1.1.0".to_string(),
            backend: BackendKind::LocalRetrievalPro,
            endpoint_url: None,
            api_key_env: None,
            cli_command: None,
            temperature: 0.1,
            top_p: 0.90,
            max_tokens: 4096,
            max_tool_steps: 10,
            authorized: true,
            pricing: Some(PricingSchedule {
                input_per_million_usd: 0.30,
                output_per_million_usd: 0.90,
                cached_input_per_million_usd: 0.08,
            }),
            extra_params: BTreeMap::new(),
        },
    ]
}
