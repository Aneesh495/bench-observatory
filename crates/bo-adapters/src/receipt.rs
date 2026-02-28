use bo_domain::{
    BoResult, FinishReason, ModelSubjectConfig, ReceiptSigner, SamplingReceipt, canonical_sha256,
    sha256_str,
};
use chrono::Utc;
use uuid::Uuid;

pub struct ReceiptParams<'a> {
    pub subject: &'a ModelSubjectConfig,
    pub seed: u64,
    pub request_payload: &'a str,
    pub response_payload: &'a str,
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
    pub cached_tokens: u64,
    pub wall_time_ms: u64,
    pub finish_reason: FinishReason,
    pub retry_count: u32,
    pub cache_hit: bool,
}

/// Estimates deterministic token count from text length when running offline
/// local backends without an external tokenizer server.
pub fn estimate_tokens(text: &str) -> u64 {
    if text.is_empty() {
        0
    } else {
        ((text.len() as f64) / 3.8).ceil().max(1.0) as u64
    }
}

/// Builds and HMAC-signs a `SamplingReceipt` with request/response provenance hashes.
pub fn build_signed_receipt(
    params: ReceiptParams<'_>,
    signer: &ReceiptSigner,
) -> BoResult<SamplingReceipt> {
    let cost_usd = params.subject.pricing.as_ref().map(|p| {
        p.compute_cost_usd(
            params.prompt_tokens,
            params.completion_tokens,
            params.cached_tokens,
        )
    });
    let receipt_id = format!("rcpt-{}", Uuid::new_v4());
    let request_hash = sha256_str(params.request_payload);
    let response_hash = sha256_str(params.response_payload);
    let timestamp_utc = Utc::now().to_rfc3339();

    let mut receipt = SamplingReceipt {
        receipt_id,
        subject_id: params.subject.subject_id.clone(),
        model_version: params.subject.model_version.clone(),
        backend: params.subject.backend,
        seed: params.seed,
        temperature: params.subject.temperature,
        top_p: params.subject.top_p,
        max_tokens: params.subject.max_tokens,
        prompt_tokens: params.prompt_tokens,
        completion_tokens: params.completion_tokens,
        cached_tokens: params.cached_tokens,
        wall_time_ms: params.wall_time_ms,
        cost_usd,
        finish_reason: params.finish_reason,
        retry_count: params.retry_count,
        cache_hit: params.cache_hit,
        request_hash,
        response_hash,
        timestamp_utc,
        signing_key_id: signer.key_id().to_string(),
        signature_hex: String::new(),
    };
    receipt.signature_hex = sign_sampling_receipt(signer, &receipt)?;
    Ok(receipt)
}

pub fn sign_sampling_receipt(
    signer: &ReceiptSigner,
    receipt: &SamplingReceipt,
) -> BoResult<String> {
    let mut copy = receipt.clone();
    copy.signature_hex.clear();
    let hash = canonical_sha256(&copy)?;
    signer.sign_str(&hash)
}

pub fn verify_sampling_receipt(
    signer: &ReceiptSigner,
    receipt: &SamplingReceipt,
) -> BoResult<bool> {
    let mut copy = receipt.clone();
    let sig = std::mem::take(&mut copy.signature_hex);
    let hash = canonical_sha256(&copy)?;
    signer.verify_str(&hash, &sig)
}
