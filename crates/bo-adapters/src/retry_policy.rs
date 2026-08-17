use serde::{Deserialize, Serialize};

/// Classification of an external provider HTTP or subprocess failure deciding whether to retry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RetryDisposition {
    RetryWithBackoff,
    FailFastAuth,
    FailFastClientError,
    RetryRateLimited,
}

/// Deterministic bounded exponential backoff schedule parameters for HTTP/CLI model calls.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdapterRetryPolicy {
    pub max_attempts: u32,
    pub base_delay_ms: u64,
    pub max_delay_ms: u64,
}

impl Default for AdapterRetryPolicy {
    fn default() -> Self {
        Self {
            max_attempts: 4,
            base_delay_ms: 250,
            max_delay_ms: 15_000,
        }
    }
}

/// Classifies an HTTP status code into fail-fast vs retryable buckets.
pub fn classify_http_status(status: u16) -> RetryDisposition {
    match status {
        401 | 403 => RetryDisposition::FailFastAuth,
        429 | 529 => RetryDisposition::RetryRateLimited,
        408 | 500..=599 => RetryDisposition::RetryWithBackoff,
        400..=499 => RetryDisposition::FailFastClientError,
        _ => RetryDisposition::RetryWithBackoff,
    }
}

/// Computes deterministic full-jitter backoff duration in milliseconds from `(attempt, seed, retry_after)`.
pub fn compute_backoff_ms(
    policy: &AdapterRetryPolicy,
    attempt: u32,
    seed: u64,
    retry_after_secs: Option<u64>,
) -> u64 {
    if let Some(ra) = retry_after_secs {
        let hinted = ra.saturating_mul(1000).max(policy.base_delay_ms);
        return hinted.min(policy.max_delay_ms);
    }
    let exp = policy.base_delay_ms.saturating_mul(1u64 << attempt.min(12));
    let capped = exp.min(policy.max_delay_ms).max(1);
    let mix = seed
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add((attempt as u64).wrapping_mul(1_442_695_040_888_963_407));
    let jitter_pct = 50 + (mix % 51); // 50%..100% deterministic bounded jitter
    ((capped * jitter_pct) / 100).max(policy.base_delay_ms.min(capped))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distinguishes_auth_fail_fast_from_transient_and_rate_limit() {
        assert_eq!(classify_http_status(401), RetryDisposition::FailFastAuth);
        assert_eq!(classify_http_status(403), RetryDisposition::FailFastAuth);
        assert_eq!(
            classify_http_status(429),
            RetryDisposition::RetryRateLimited
        );
        assert_eq!(
            classify_http_status(503),
            RetryDisposition::RetryWithBackoff
        );
        assert_eq!(
            classify_http_status(400),
            RetryDisposition::FailFastClientError
        );
    }

    #[test]
    fn backoff_respects_retry_after_and_max_cap() {
        let p = AdapterRetryPolicy::default();
        assert_eq!(compute_backoff_ms(&p, 0, 7, Some(30)), 15_000);
        let b1 = compute_backoff_ms(&p, 2, 11, None);
        assert!((500..=1000).contains(&b1));
    }
}
