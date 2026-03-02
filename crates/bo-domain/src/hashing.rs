use std::collections::BTreeMap;

use hmac::{Hmac, Mac};
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::error::{BoError, BoResult};

type HmacSha256 = Hmac<Sha256>;

/// Computes lowercase hex SHA-256 over raw bytes.
pub fn sha256_bytes(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}

/// Computes lowercase hex SHA-256 over a UTF-8 string.
pub fn sha256_str(input: &str) -> String {
    sha256_bytes(input.as_bytes())
}

/// Recursively sorts JSON object keys so semantically identical objects yield
/// identical canonical byte strings across serialization runs.
pub fn canonicalize_json_value(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut sorted = BTreeMap::new();
            for (k, v) in map {
                sorted.insert(k.clone(), canonicalize_json_value(v));
            }
            let mut out = serde_json::Map::new();
            for (k, v) in sorted {
                out.insert(k, v);
            }
            Value::Object(out)
        }
        Value::Array(items) => Value::Array(items.iter().map(canonicalize_json_value).collect()),
        Value::Number(num) => {
            if num.is_i64() || num.is_u64() {
                Value::Number(num.clone())
            } else if let Some(f) = num.as_f64() {
                if f.is_finite() {
                    let scaled = (f * 1_000_000_000.0).round() as i128;
                    Value::String(format!("f9:{scaled}"))
                } else {
                    Value::Null
                }
            } else {
                Value::Number(num.clone())
            }
        }
        other => other.clone(),
    }
}

/// Serializes any `Serialize` value into canonical sorted-key JSON.
pub fn canonical_json_string<T: Serialize>(value: &T) -> BoResult<String> {
    let raw = serde_json::to_value(value).map_err(|source| BoError::Serialization {
        context: "canonical_json_string(to_value)".to_string(),
        source,
    })?;
    let canon = canonicalize_json_value(&raw);
    serde_json::to_string(&canon).map_err(|source| BoError::Serialization {
        context: "canonical_json_string(to_string)".to_string(),
        source,
    })
}

/// Computes SHA-256 over the canonical JSON encoding of a value.
pub fn canonical_sha256<T: Serialize>(value: &T) -> BoResult<String> {
    let canon = canonical_json_string(value)?;
    Ok(sha256_str(&canon))
}

/// Computes a binary SHA-256 Merkle root over ordered leaf hex digests.
/// Returns the SHA-256 of `"empty"` when `leaves` is empty.
pub fn merkle_root_hex(leaves: &[String]) -> String {
    if leaves.is_empty() {
        return sha256_str("empty");
    }
    let mut layer: Vec<String> = leaves.to_vec();
    while layer.len() > 1 {
        let mut next = Vec::with_capacity(layer.len().div_ceil(2));
        for pair in layer.chunks(2) {
            let left = &pair[0];
            let right = if pair.len() == 2 { &pair[1] } else { &pair[0] };
            next.push(sha256_str(&format!("{left}:{right}")));
        }
        layer = next;
    }
    layer
        .into_iter()
        .next()
        .unwrap_or_else(|| sha256_str("empty"))
}

/// HMAC-SHA256 signer used for deterministic local provenance seals and
/// sampling receipt verification.
#[derive(Debug, Clone)]
pub struct ReceiptSigner {
    key_id: String,
    secret: Vec<u8>,
}

impl ReceiptSigner {
    pub fn new(key_id: impl Into<String>, secret: impl AsRef<[u8]>) -> BoResult<Self> {
        let secret_bytes = secret.as_ref().to_vec();
        if secret_bytes.len() < 16 {
            return Err(BoError::Validation {
                field: "signing_secret".to_string(),
                message: "signing secret must be at least 16 bytes".to_string(),
            });
        }
        Ok(Self {
            key_id: key_id.into(),
            secret: secret_bytes,
        })
    }

    /// Deterministic offline key derived from the suite domain separator so
    /// reproducible local campaigns yield verifiable signatures without leaking
    /// external credentials.
    pub fn offline_reproducible_default() -> Self {
        Self {
            key_id: "bo-offline-reproducible-v1".to_string(),
            secret: b"bench-observatory-offline-seal-key-v1".to_vec(),
        }
    }

    pub fn key_id(&self) -> &str {
        &self.key_id
    }

    pub fn sign_str(&self, payload: &str) -> BoResult<String> {
        let mut mac =
            HmacSha256::new_from_slice(&self.secret).map_err(|_| BoError::Validation {
                field: "hmac_key".to_string(),
                message: "invalid HMAC key length".to_string(),
            })?;
        mac.update(payload.as_bytes());
        Ok(hex::encode(mac.finalize().into_bytes()))
    }

    pub fn sign_canonical<T: Serialize>(&self, value: &T) -> BoResult<String> {
        let canon = canonical_json_string(value)?;
        self.sign_str(&canon)
    }

    pub fn verify_str(&self, payload: &str, signature_hex: &str) -> BoResult<bool> {
        let sig_bytes = hex::decode(signature_hex).map_err(|e| BoError::Validation {
            field: "signature_hex".to_string(),
            message: format!("invalid hex signature: {e}"),
        })?;
        let mut mac =
            HmacSha256::new_from_slice(&self.secret).map_err(|_| BoError::Validation {
                field: "hmac_key".to_string(),
                message: "invalid HMAC key length".to_string(),
            })?;
        mac.update(payload.as_bytes());
        Ok(mac.verify_slice(&sig_bytes).is_ok())
    }

    pub fn verify_canonical<T: Serialize>(&self, value: &T, signature_hex: &str) -> BoResult<bool> {
        let canon = canonical_json_string(value)?;
        self.verify_str(&canon, signature_hex)
    }
}
