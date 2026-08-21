use std::time::Duration;
use fetchr_http::HttpError;
use crate::error::DownloadError;

#[derive(Debug, Clone)]
pub struct RetryPolicy {
    pub max_retries: u32,
    pub initial_delay: Duration,
    pub max_delay: Duration,
    pub backoff_factor: f64,
}

impl Default for RetryPolicy {
    fn default() -> Self {
        Self {
            max_retries: 5,
            initial_delay: Duration::from_secs(1),
            max_delay: Duration::from_secs(30),
            backoff_factor: 2.0,
        }
    }
}

impl RetryPolicy {
    pub fn calculate_delay(&self, attempt: u32) -> Duration {
        if attempt == 0 {
            return Duration::ZERO;
        }

        let delay_secs = self.initial_delay.as_secs_f64()
            * self.backoff_factor.powi((attempt - 1) as i32);
        
        let capped_secs = delay_secs.min(self.max_delay.as_secs_f64());
        
        // Add ±20% jitter
        let jitter = (rand_simple(attempt) - 0.5) * 0.4 * capped_secs;
        let final_secs = (capped_secs + jitter).max(0.1);

        Duration::from_secs_f64(final_secs)
    }

    pub fn is_retryable(&self, err: &DownloadError) -> bool {
        match err {
            DownloadError::Http(http_err) => match http_err {
                HttpError::Reqwest(e) => e.is_connect() || e.is_timeout() || e.is_request(),
                HttpError::HttpStatus { status, .. } => *status == 429 || *status >= 500,
                HttpError::RangeNotSupported => false,
                HttpError::InvalidUrl(_) => false,
                HttpError::HeaderParse(_) => false,
            },
            DownloadError::Storage(storage_err) => matches!(storage_err, fetchr_storage::StorageError::Io { .. }),
            _ => false,
        }
    }
}

/// Simple pseudo-random generator without external heavy dependencies.
fn rand_simple(seed: u32) -> f64 {
    let mut x = seed.wrapping_add(0x9e3779b9);
    x ^= x >> 16;
    x = x.wrapping_mul(0x85ebca6b);
    x ^= x >> 13;
    x = x.wrapping_mul(0xc2b2ae35);
    x ^= x >> 16;
    (x as f64) / (u32::MAX as f64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_backoff_calculation() {
        let policy = RetryPolicy::default();
        let d1 = policy.calculate_delay(1);
        let d2 = policy.calculate_delay(2);
        let d3 = policy.calculate_delay(3);

        assert!(d1.as_secs_f64() >= 0.8 && d1.as_secs_f64() <= 1.2);
        assert!(d2.as_secs_f64() >= 1.6 && d2.as_secs_f64() <= 2.4);
        assert!(d3.as_secs_f64() >= 3.2 && d3.as_secs_f64() <= 4.8);
    }
}
