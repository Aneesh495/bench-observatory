use std::path::Path;

use bo_domain::{AuditChain, AuditChainEntry, BoResult, ReceiptSigner};

use crate::campaign::{read_jsonl, write_jsonl};

/// Appends a signed hash-chained audit entry to `<bundle_dir>/audit_chain.jsonl`.
pub fn append_bundle_audit_event(
    bundle_dir: &Path,
    event_type: &str,
    actor: &str,
    subject_ref: &str,
    detail: &str,
    signer: &ReceiptSigner,
) -> BoResult<AuditChainEntry> {
    let path = bundle_dir.join("audit_chain.jsonl");
    let entries: Vec<AuditChainEntry> = read_jsonl(&path)?;
    let mut chain = AuditChain { entries };
    let entry = chain.append(event_type, actor, subject_ref, detail, signer)?;
    write_jsonl(&path, &chain.entries)?;
    Ok(entry)
}

/// Loads and verifies `<bundle_dir>/audit_chain.jsonl`.
pub fn verify_bundle_audit_chain(bundle_dir: &Path, signer: &ReceiptSigner) -> BoResult<usize> {
    let path = bundle_dir.join("audit_chain.jsonl");
    let entries: Vec<AuditChainEntry> = read_jsonl(&path)?;
    let count = entries.len();
    let chain = AuditChain { entries };
    chain.verify(signer)?;
    Ok(count)
}
