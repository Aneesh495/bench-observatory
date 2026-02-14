use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Coarse taxonomy for sandbox, model, and verification failures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCategory {
    None,
    Timeout,
    Oom,
    PolicyViolation,
    NetworkBlocked,
    EnvError,
    CompileError,
    RuntimeError,
    SchemaMismatch,
    AdapterError,
    TamperDetected,
    ValidationError,
    ResourceExhausted,
    Interrupted,
}

impl ErrorCategory {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Timeout => "timeout",
            Self::Oom => "oom",
            Self::PolicyViolation => "policy_violation",
            Self::NetworkBlocked => "network_blocked",
            Self::EnvError => "env_error",
            Self::CompileError => "compile_error",
            Self::RuntimeError => "runtime_error",
            Self::SchemaMismatch => "schema_mismatch",
            Self::AdapterError => "adapter_error",
            Self::TamperDetected => "tamper_detected",
            Self::ValidationError => "validation_error",
            Self::ResourceExhausted => "resource_exhausted",
            Self::Interrupted => "interrupted",
        }
    }

    pub fn is_environment_fault(&self) -> bool {
        matches!(
            self,
            Self::Timeout
                | Self::Oom
                | Self::PolicyViolation
                | Self::NetworkBlocked
                | Self::EnvError
                | Self::ResourceExhausted
                | Self::Interrupted
        )
    }
}

/// Typed domain errors across Bench Observatory subsystems.
#[derive(Debug, Error)]
pub enum BoError {
    #[error("configuration version '{version}' is unsupported or incompatible: {reason}")]
    UnsupportedConfigVersion { version: String, reason: String },

    #[error("validation failed ({field}): {message}")]
    Validation { field: String, message: String },

    #[error("task '{task_id}' is sealed and immutable: {reason}")]
    SealedImmutabilityViolation { task_id: String, reason: String },

    #[error("leakage or contamination violation ({rule}): {detail}")]
    LeakageViolation { rule: String, detail: String },

    #[error("sandbox policy blocked operation ({category:?}): {detail}")]
    SandboxPolicy {
        category: ErrorCategory,
        detail: String,
    },

    #[error("adapter '{adapter}' failed ({category:?}): {detail}")]
    Adapter {
        adapter: String,
        category: ErrorCategory,
        detail: String,
    },

    #[error("verification check '{check}' failed: {detail}")]
    VerificationFailed { check: String, detail: String },

    #[error("entity not found: {kind} '{id}'")]
    NotFound { kind: String, id: String },

    #[error("resource limit exceeded ({resource}): {detail}")]
    ResourceExhausted { resource: String, detail: String },

    #[error("io failure during {context}: {source}")]
    Io {
        context: String,
        #[source]
        source: std::io::Error,
    },

    #[error("serialization failure during {context}: {source}")]
    Serialization {
        context: String,
        #[source]
        source: serde_json::Error,
    },
}

impl BoError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::UnsupportedConfigVersion { .. } => "E_CONFIG_VERSION",
            Self::Validation { .. } => "E_VALIDATION",
            Self::SealedImmutabilityViolation { .. } => "E_SEALED_IMMUTABLE",
            Self::LeakageViolation { .. } => "E_LEAKAGE",
            Self::SandboxPolicy { .. } => "E_SANDBOX_POLICY",
            Self::Adapter { .. } => "E_ADAPTER",
            Self::VerificationFailed { .. } => "E_VERIFICATION_FAILED",
            Self::NotFound { .. } => "E_NOT_FOUND",
            Self::ResourceExhausted { .. } => "E_RESOURCE_EXHAUSTED",
            Self::Io { .. } => "E_IO",
            Self::Serialization { .. } => "E_SERIALIZATION",
        }
    }

    pub fn category(&self) -> ErrorCategory {
        match self {
            Self::UnsupportedConfigVersion { .. } | Self::Validation { .. } => {
                ErrorCategory::ValidationError
            }
            Self::SealedImmutabilityViolation { .. } | Self::VerificationFailed { .. } => {
                ErrorCategory::TamperDetected
            }
            Self::LeakageViolation { .. } => ErrorCategory::PolicyViolation,
            Self::SandboxPolicy { category, .. } => *category,
            Self::Adapter { category, .. } => *category,
            Self::NotFound { .. } => ErrorCategory::ValidationError,
            Self::ResourceExhausted { .. } => ErrorCategory::ResourceExhausted,
            Self::Io { .. } => ErrorCategory::EnvError,
            Self::Serialization { .. } => ErrorCategory::SchemaMismatch,
        }
    }

    pub fn http_status_code(&self) -> u16 {
        match self {
            Self::UnsupportedConfigVersion { .. } | Self::Validation { .. } => 400,
            Self::SealedImmutabilityViolation { .. } | Self::LeakageViolation { .. } => 409,
            Self::SandboxPolicy { .. } => 403,
            Self::Adapter { .. } => 502,
            Self::VerificationFailed { .. } => 422,
            Self::NotFound { .. } => 404,
            Self::ResourceExhausted { .. } => 429,
            Self::Io { .. } | Self::Serialization { .. } => 500,
        }
    }
}

pub type BoResult<T> = Result<T, BoError>;

/// Machine-readable typed error envelope emitted by CLI, HTTP API, and evidence logs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TypedErrorEnvelope {
    pub code: String,
    pub category: ErrorCategory,
    pub message: String,
    pub recoverable: bool,
}

impl From<&BoError> for TypedErrorEnvelope {
    fn from(err: &BoError) -> Self {
        Self {
            code: err.code().to_string(),
            category: err.category(),
            message: err.to_string(),
            recoverable: matches!(
                err.category(),
                ErrorCategory::Timeout | ErrorCategory::AdapterError | ErrorCategory::Interrupted
            ),
        }
    }
}
