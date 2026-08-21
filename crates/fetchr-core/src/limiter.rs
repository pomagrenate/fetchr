use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::Mutex;

#[derive(Clone)]
pub struct RateLimiter {
    bytes_per_sec: Arc<AtomicU64>,
    state: Arc<Mutex<LimiterState>>,
}

struct LimiterState {
    last_check: Instant,
    tokens: f64,
}

impl RateLimiter {
    pub fn new(bytes_per_sec: Option<u64>) -> Self {
        Self {
            bytes_per_sec: Arc::new(AtomicU64::new(bytes_per_sec.unwrap_or(0))),
            state: Arc::new(Mutex::new(LimiterState {
                last_check: Instant::now(),
                tokens: bytes_per_sec.unwrap_or(0) as f64,
            })),
        }
    }

    pub fn set_limit(&self, bytes_per_sec: Option<u64>) {
        self.bytes_per_sec.store(bytes_per_sec.unwrap_or(0), Ordering::Relaxed);
    }

    pub fn get_limit(&self) -> Option<u64> {
        let val = self.bytes_per_sec.load(Ordering::Relaxed);
        if val == 0 {
            None
        } else {
            Some(val)
        }
    }

    /// Throttles async execution according to current rate limit.
    pub async fn consume(&self, bytes: u64) {
        let limit = self.bytes_per_sec.load(Ordering::Relaxed);
        if limit == 0 || bytes == 0 {
            return;
        }

        let mut delay_dur = None;

        {
            let mut state = self.state.lock().await;
            let now = Instant::now();
            let elapsed = now.duration_since(state.last_check).as_secs_f64();
            state.last_check = now;

            // Replenish tokens based on rate limit
            state.tokens = (state.tokens + elapsed * (limit as f64)).min(limit as f64 * 2.0);

            if state.tokens < bytes as f64 {
                let missing = bytes as f64 - state.tokens;
                let wait_secs = missing / (limit as f64);
                delay_dur = Some(Duration::from_secs_f64(wait_secs));
                state.tokens = 0.0;
            } else {
                state.tokens -= bytes as f64;
            }
        }

        if let Some(dur) = delay_dur {
            tokio::time::sleep(dur).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_rate_limiter_unlimited() {
        let limiter = RateLimiter::new(None);
        let start = Instant::now();
        limiter.consume(1_000_000).await;
        assert!(start.elapsed() < Duration::from_millis(50));
    }
}
