use std::time::{Duration, Instant};

use rand::Rng;
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

/// Client-side token bucket rate limiter and deterministic exponential backoff
/// scheduler for external model API endpoints.
#[derive(Debug, Clone)]
pub struct AdapterRateLimiter {
    capacity: f64,
    refill_per_sec: f64,
    tokens: f64,
    last_refill: Instant,
    rng: ChaCha8Rng,
}

impl AdapterRateLimiter {
    pub fn new(requests_per_minute: f64, seed: u64) -> Self {
        let cap = requests_per_minute.max(1.0);
        Self {
            capacity: cap,
            refill_per_sec: cap / 60.0,
            tokens: cap,
            last_refill: Instant::now(),
            rng: ChaCha8Rng::seed_from_u64(seed),
        }
    }

    pub fn try_acquire(&mut self, cost: f64) -> bool {
        let elapsed = self.last_refill.elapsed().as_secs_f64();
        if elapsed > 0.0 {
            self.tokens = (self.tokens + elapsed * self.refill_per_sec).min(self.capacity);
            self.last_refill = Instant::now();
        }
        if cost <= self.tokens {
            self.tokens -= cost;
            true
        } else {
            false
        }
    }

    /// Computes bounded full-jitter retry delay for transient 429/5xx responses.
    pub fn next_backoff(&mut self, attempt: u32, base_ms: u64, max_ms: u64) -> Duration {
        let exp = 1u64 << attempt.min(10);
        let cap = base_ms.saturating_mul(exp).min(max_ms).max(1);
        let jittered = self.rng.random_range((cap / 2).max(1)..=cap);
        Duration::from_millis(jittered)
    }
}
