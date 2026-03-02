use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::error::{BoError, BoResult};

/// Explicit configuration schema version. Incompatible versions are rejected
/// before mutating any state or running benchmarks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConfigVersion {
    #[serde(rename = "bo.config.v1")]
    V1,
}

/// Supported model and baseline execution backends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BackendKind {
    LocalSynthFast,
    LocalSynthBeam,
    LocalRetrievalPro,
    DeterministicBaseline,
    OracleReference,
    AdversarialFalseComplete,
    OpenAiCompat,
    AnthropicCompat,
    GeminiCompat,
    SubprocessCli,
}

impl BackendKind {
    pub fn is_offline_local(&self) -> bool {
        matches!(
            self,
            Self::LocalSynthFast
                | Self::LocalSynthBeam
                | Self::LocalRetrievalPro
                | Self::DeterministicBaseline
                | Self::OracleReference
                | Self::AdversarialFalseComplete
        )
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::LocalSynthFast => "local_synth_fast",
            Self::LocalSynthBeam => "local_synth_beam",
            Self::LocalRetrievalPro => "local_retrieval_pro",
            Self::DeterministicBaseline => "deterministic_baseline",
            Self::OracleReference => "oracle_reference",
            Self::AdversarialFalseComplete => "adversarial_false_complete",
            Self::OpenAiCompat => "openai_compat",
            Self::AnthropicCompat => "anthropic_compat",
            Self::GeminiCompat => "gemini_compat",
            Self::SubprocessCli => "subprocess_cli",
        }
    }
}

/// Token pricing schedule per 1M tokens in USD.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PricingSchedule {
    pub input_per_million_usd: f64,
    pub output_per_million_usd: f64,
    pub cached_input_per_million_usd: f64,
}

impl PricingSchedule {
    pub fn compute_cost_usd(
        &self,
        prompt_tokens: u64,
        completion_tokens: u64,
        cached_tokens: u64,
    ) -> f64 {
        let uncached_prompt = prompt_tokens.saturating_sub(cached_tokens) as f64;
        let cached = cached_tokens as f64;
        let completion = completion_tokens as f64;
        (uncached_prompt * self.input_per_million_usd
            + cached * self.cached_input_per_million_usd
            + completion * self.output_per_million_usd)
            / 1_000_000.0
    }
}

/// Configured model or baseline subject under evaluation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModelSubjectConfig {
    pub subject_id: String,
    pub display_name: String,
    pub model_version: String,
    pub backend: BackendKind,
    pub endpoint_url: Option<String>,
    pub api_key_env: Option<String>,
    pub cli_command: Option<Vec<String>>,
    pub temperature: f64,
    pub top_p: f64,
    pub max_tokens: u32,
    pub max_tool_steps: u32,
    pub authorized: bool,
    pub pricing: Option<PricingSchedule>,
    pub extra_params: BTreeMap<String, String>,
}

impl ModelSubjectConfig {
    pub fn validate(&self) -> BoResult<()> {
        if self.subject_id.trim().is_empty() {
            return Err(BoError::Validation {
                field: "subject_id".to_string(),
                message: "subject_id cannot be empty".to_string(),
            });
        }
        if !self.authorized {
            return Err(BoError::Validation {
                field: "authorized".to_string(),
                message: format!("subject '{}' is not marked authorized", self.subject_id),
            });
        }
        if !(0.0..=2.0).contains(&self.temperature) {
            return Err(BoError::Validation {
                field: "temperature".to_string(),
                message: "temperature must be in [0.0, 2.0]".to_string(),
            });
        }
        if !(0.0..=1.0).contains(&self.top_p) || self.top_p <= 0.0 {
            return Err(BoError::Validation {
                field: "top_p".to_string(),
                message: "top_p must be in (0.0, 1.0]".to_string(),
            });
        }
        if self.max_tokens == 0 || self.max_tokens > 131_072 {
            return Err(BoError::Validation {
                field: "max_tokens".to_string(),
                message: "max_tokens must be in 1..=131072".to_string(),
            });
        }
        if matches!(
            self.backend,
            BackendKind::OpenAiCompat | BackendKind::AnthropicCompat | BackendKind::GeminiCompat
        ) && self.endpoint_url.as_deref().unwrap_or("").trim().is_empty()
        {
            return Err(BoError::Validation {
                field: "endpoint_url".to_string(),
                message: format!("HTTP adapter '{}' requires endpoint_url", self.subject_id),
            });
        }
        Ok(())
    }
}

/// Resource isolation policy enforced per sandboxed task run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResourcePolicy {
    pub cpu_time_secs: u64,
    pub wall_timeout_ms: u64,
    pub memory_limit_mb: u64,
    pub max_stdout_bytes: usize,
    pub max_stderr_bytes: usize,
    pub max_output_files: usize,
    pub max_patch_bytes: usize,
    pub network_enabled: bool,
    pub allow_host_env: bool,
}

impl Default for ResourcePolicy {
    fn default() -> Self {
        Self {
            cpu_time_secs: 15,
            wall_timeout_ms: 15_000,
            memory_limit_mb: 512,
            max_stdout_bytes: 262_144,
            max_stderr_bytes: 262_144,
            max_output_files: 64,
            max_patch_bytes: 524_288,
            network_enabled: false,
            allow_host_env: false,
        }
    }
}

impl ResourcePolicy {
    pub fn validate(&self) -> BoResult<()> {
        if self.cpu_time_secs == 0 || self.cpu_time_secs > 300 {
            return Err(BoError::Validation {
                field: "cpu_time_secs".to_string(),
                message: "cpu_time_secs must be in 1..=300".to_string(),
            });
        }
        if self.wall_timeout_ms < 50 || self.wall_timeout_ms > 300_000 {
            return Err(BoError::Validation {
                field: "wall_timeout_ms".to_string(),
                message: "wall_timeout_ms must be in 50..=300000".to_string(),
            });
        }
        if self.memory_limit_mb < 32 || self.memory_limit_mb > 8192 {
            return Err(BoError::Validation {
                field: "memory_limit_mb".to_string(),
                message: "memory_limit_mb must be in 32..=8192".to_string(),
            });
        }
        if self.max_stdout_bytes == 0 || self.max_stderr_bytes == 0 {
            return Err(BoError::Validation {
                field: "max_stdout_bytes".to_string(),
                message: "output stream limits must be positive".to_string(),
            });
        }
        Ok(())
    }
}

/// Bounded storage budget enforced across local campaign artifacts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StorageBudget {
    pub max_project_bytes: u64,
    pub max_evidence_bundle_bytes: u64,
    pub max_temp_workspace_bytes: u64,
}

impl Default for StorageBudget {
    fn default() -> Self {
        Self {
            max_project_bytes: 5_000_000_000,
            max_evidence_bundle_bytes: 250_000_000,
            max_temp_workspace_bytes: 64_000_000,
        }
    }
}

/// Top-level versioned benchmark campaign configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CampaignConfig {
    pub schema_version: ConfigVersion,
    pub campaign_id: String,
    pub suite_id: String,
    pub split: String,
    pub seeds: Vec<u64>,
    pub pass_k_values: Vec<usize>,
    pub subjects: Vec<ModelSubjectConfig>,
    pub default_resource_policy: ResourcePolicy,
    pub storage_budget: StorageBudget,
    pub contamination_cutoff_utc: String,
    pub enable_mutation_testing: bool,
    pub enable_rubric_judge: bool,
    pub max_total_wall_secs: u64,
    pub offline_mode: bool,
}

impl CampaignConfig {
    pub fn validate(&self) -> BoResult<()> {
        if self.campaign_id.trim().is_empty() {
            return Err(BoError::Validation {
                field: "campaign_id".to_string(),
                message: "campaign_id cannot be empty".to_string(),
            });
        }
        if self.seeds.is_empty() {
            return Err(BoError::Validation {
                field: "seeds".to_string(),
                message: "at least one RNG seed is required".to_string(),
            });
        }
        if self.pass_k_values.is_empty() || self.pass_k_values.contains(&0) {
            return Err(BoError::Validation {
                field: "pass_k_values".to_string(),
                message: "pass_k_values must contain positive integers".to_string(),
            });
        }
        let max_k = *self.pass_k_values.iter().max().unwrap_or(&1);
        if self.seeds.len() < max_k {
            return Err(BoError::Validation {
                field: "seeds".to_string(),
                message: format!(
                    "need at least max(pass_k_values)={max_k} seeds, found {}",
                    self.seeds.len()
                ),
            });
        }
        if self.subjects.is_empty() {
            return Err(BoError::Validation {
                field: "subjects".to_string(),
                message: "at least one authorized model subject is required".to_string(),
            });
        }
        for subject in &self.subjects {
            subject.validate()?;
            if self.offline_mode && !subject.backend.is_offline_local() {
                return Err(BoError::Validation {
                    field: "offline_mode".to_string(),
                    message: format!(
                        "subject '{}' uses network backend '{}' while offline_mode=true",
                        subject.subject_id,
                        subject.backend.as_str()
                    ),
                });
            }
        }
        self.default_resource_policy.validate()?;
        Ok(())
    }
}

/// Validates a raw JSON string as a versioned `CampaignConfig`, rejecting
/// missing or unknown `schema_version` values before deserialization continues.
pub fn parse_campaign_config_json(raw: &str) -> BoResult<CampaignConfig> {
    let val: serde_json::Value =
        serde_json::from_str(raw).map_err(|source| BoError::Serialization {
            context: "parse_campaign_config_json".to_string(),
            source,
        })?;
    let ver = val
        .get("schema_version")
        .and_then(|v| v.as_str())
        .unwrap_or("<missing>");
    if ver != "bo.config.v1" {
        return Err(BoError::UnsupportedConfigVersion {
            version: ver.to_string(),
            reason: "expected 'bo.config.v1'".to_string(),
        });
    }
    let cfg: CampaignConfig =
        serde_json::from_value(val).map_err(|source| BoError::Serialization {
            context: "decode CampaignConfig".to_string(),
            source,
        })?;
    cfg.validate()?;
    Ok(cfg)
}
