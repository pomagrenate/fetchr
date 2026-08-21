use std::time::{Duration, Instant};
use tracing::debug;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConcurrencyDecision {
    Increase(usize),
    Decrease(usize),
    Maintain(usize),
}

#[derive(Debug, Clone)]
pub struct SchedulerConfig {
    pub min_concurrency: usize,
    pub max_concurrency: usize,
    pub sample_interval: Duration,
    pub cooldown_interval: Duration,
    pub growth_threshold: f64,  // 0.05 = 5% gain needed to scale up
    pub decay_threshold: f64,   // 0.10 = 10% drop causes scale down
}

impl Default for SchedulerConfig {
    fn default() -> Self {
        Self {
            min_concurrency: 2,
            max_concurrency: 16,
            sample_interval: Duration::from_secs(1),
            cooldown_interval: Duration::from_secs(2),
            growth_threshold: 0.05,
            decay_threshold: 0.10,
        }
    }
}

pub struct AdaptiveScheduler {
    config: SchedulerConfig,
    current_concurrency: usize,
    last_sample_time: Instant,
    last_throughput_bps: u64,
    last_scaling_time: Instant,
}

impl AdaptiveScheduler {
    pub fn new(initial_concurrency: usize, config: SchedulerConfig) -> Self {
        let concurrency = initial_concurrency
            .max(config.min_concurrency)
            .min(config.max_concurrency);

        let now = Instant::now();
        Self {
            config,
            current_concurrency: concurrency,
            last_sample_time: now,
            last_throughput_bps: 0,
            last_scaling_time: now,
        }
    }

    pub fn current_concurrency(&self) -> usize {
        self.current_concurrency
    }

    /// Evaluates current transfer throughput and returns concurrency scaling decision.
    pub fn evaluate(&mut self, current_throughput_bps: u64) -> ConcurrencyDecision {
        let now = Instant::now();

        // 1. Check sample interval
        if now.duration_since(self.last_sample_time) < self.config.sample_interval {
            return ConcurrencyDecision::Maintain(self.current_concurrency);
        }

        self.last_sample_time = now;

        // 2. Check cooldown interval
        if now.duration_since(self.last_scaling_time) < self.config.cooldown_interval {
            self.last_throughput_bps = current_throughput_bps;
            return ConcurrencyDecision::Maintain(self.current_concurrency);
        }

        let prev_speed = self.last_throughput_bps as f64;
        let curr_speed = current_throughput_bps as f64;
        self.last_throughput_bps = current_throughput_bps;

        if prev_speed <= 0.0 {
            return ConcurrencyDecision::Maintain(self.current_concurrency);
        }

        let ratio = (curr_speed - prev_speed) / prev_speed;

        if ratio >= self.config.growth_threshold && self.current_concurrency < self.config.max_concurrency {
            self.current_concurrency += 1;
            self.last_scaling_time = now;
            debug!("AdaptiveScheduler: Throughput increased by {:.1}%. Scaling concurrency UP to {}", ratio * 100.0, self.current_concurrency);
            ConcurrencyDecision::Increase(self.current_concurrency)
        } else if ratio <= -self.config.decay_threshold && self.current_concurrency > self.config.min_concurrency {
            self.current_concurrency -= 1;
            self.last_scaling_time = now;
            debug!("AdaptiveScheduler: Throughput degraded by {:.1}%. Scaling concurrency DOWN to {}", ratio.abs() * 100.0, self.current_concurrency);
            ConcurrencyDecision::Decrease(self.current_concurrency)
        } else {
            ConcurrencyDecision::Maintain(self.current_concurrency)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_adaptive_scaling() {
        let mut config = SchedulerConfig::default();
        config.sample_interval = Duration::from_millis(10);
        config.cooldown_interval = Duration::from_millis(10);

        let mut scheduler = AdaptiveScheduler::new(4, config);
        assert_eq!(scheduler.current_concurrency(), 4);

        std::thread::sleep(Duration::from_millis(15));
        // Initial throughput baseline
        scheduler.evaluate(10_000_000);

        std::thread::sleep(Duration::from_millis(15));
        // Throughput jumps 20% -> should scale up to 5
        let decision = scheduler.evaluate(12_000_000);
        assert_eq!(decision, ConcurrencyDecision::Increase(5));
        assert_eq!(scheduler.current_concurrency(), 5);
    }
}
