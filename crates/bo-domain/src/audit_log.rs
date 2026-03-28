use chrono::Utc;
use serde::{Deserialize, Serialize};

use crate::error::{BoError, BoResult};
use crate::hashing::{ReceiptSigner, canonical_sha256, sha256_str};

/// Append-only hash-chained audit entry recording critical lifecycle transitions
/// (suite bootstrap, task authoring, cryptographic sealing, campaign execution,
/// independent verification, and negative-control runs).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditChainEntry {
    pub sequence: u64,
    pub event_type: String,
    pub actor: String,
    pub subject_ref: String,
    pub detail: String,
    pub timestamp_utc: String,
    pub prev_hash: String,
    pub entry_hash: String,
    pub signature_hex: String,
}

/// In-memory and JSONL-serializable hash chain guaranteeing tamper-evident ordering
/// across observatory operations.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AuditChain {
    pub entries: Vec<AuditChainEntry>,
}

impl AuditChain {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    pub fn tip_hash(&self) -> String {
        self.entries
            .last()
            .map(|e| e.entry_hash.clone())
            .unwrap_or_else(|| sha256_str("bo-audit-genesis-v1"))
    }

    pub fn append(
        &mut self,
        event_type: impl Into<String>,
        actor: impl Into<String>,
        subject_ref: impl Into<String>,
        detail: impl Into<String>,
        signer: &ReceiptSigner,
    ) -> BoResult<AuditChainEntry> {
        let sequence = self.entries.len() as u64 + 1;
        let event_type = event_type.into();
        let actor = actor.into();
        let subject_ref = subject_ref.into();
        let detail = detail.into();
        let timestamp_utc = Utc::now().to_rfc3339();
        let prev_hash = self.tip_hash();

        let unsigned_hash = canonical_sha256(&serde_json::json!({
            "sequence": sequence,
            "event_type": event_type,
            "actor": actor,
            "subject_ref": subject_ref,
            "detail": detail,
            "timestamp_utc": timestamp_utc,
            "prev_hash": prev_hash,
        }))?;
        let signature_hex = signer.sign_str(&unsigned_hash)?;

        let entry = AuditChainEntry {
            sequence,
            event_type,
            actor,
            subject_ref,
            detail,
            timestamp_utc,
            prev_hash,
            entry_hash: unsigned_hash,
            signature_hex,
        };
        self.entries.push(entry.clone());
        Ok(entry)
    }

    /// Independently verifies every sequence link, previous-hash pointer, content
    /// digest, and HMAC signature along the chain.
    pub fn verify(&self, signer: &ReceiptSigner) -> BoResult<()> {
        let mut expected_prev = sha256_str("bo-audit-genesis-v1");
        for (idx, entry) in self.entries.iter().enumerate() {
            let expected_seq = idx as u64 + 1;
            if entry.sequence != expected_seq {
                return Err(BoError::VerificationFailed {
                    check: "audit_chain_sequence".to_string(),
                    detail: format!(
                        "expected sequence {}, found {}",
                        expected_seq, entry.sequence
                    ),
                });
            }
            if entry.prev_hash != expected_prev {
                return Err(BoError::VerificationFailed {
                    check: "audit_chain_linkage".to_string(),
                    detail: format!("broken prev_hash link at sequence {}", entry.sequence),
                });
            }
            let recomputed = canonical_sha256(&serde_json::json!({
                "sequence": entry.sequence,
                "event_type": entry.event_type,
                "actor": entry.actor,
                "subject_ref": entry.subject_ref,
                "detail": entry.detail,
                "timestamp_utc": entry.timestamp_utc,
                "prev_hash": entry.prev_hash,
            }))?;
            if recomputed != entry.entry_hash {
                return Err(BoError::VerificationFailed {
                    check: "audit_chain_hash".to_string(),
                    detail: format!("entry_hash mismatch at sequence {}", entry.sequence),
                });
            }
            if !signer.verify_str(&entry.entry_hash, &entry.signature_hex)? {
                return Err(BoError::VerificationFailed {
                    check: "audit_chain_signature".to_string(),
                    detail: format!("signature mismatch at sequence {}", entry.sequence),
                });
            }
            expected_prev = entry.entry_hash.clone();
        }
        Ok(())
    }
}
