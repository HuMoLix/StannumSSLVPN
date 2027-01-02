use std::collections::HashMap;
use std::sync::Mutex;

use async_trait::async_trait;
use stannum_app::RateLimiter;
use stannum_domain::{now_unix_secs, DomainError, DomainResult};

const PRUNE_THRESHOLD: usize = 4096;
const MAX_BUCKETS: usize = 100_000;

pub struct SlidingWindowRateLimiter {
    limit_per_min: u32,
    buckets: Mutex<HashMap<String, (u64, u32)>>,
}

impl SlidingWindowRateLimiter {
    pub fn new(limit_per_min: u32) -> Self {
        Self {
            limit_per_min: limit_per_min.max(10),
            buckets: Mutex::new(HashMap::new()),
        }
    }

    #[cfg(test)]
    fn check_at_window(&self, key: &str, window: u64) -> DomainResult<()> {
        self.check_inner(key, window)
    }

    fn check_inner(&self, key: &str, window: u64) -> DomainResult<()> {
        let mut map = self
            .buckets
            .lock()
            .map_err(|_| DomainError::Internal("rate limiter lock poisoned".to_string()))?;
        if map.len() >= PRUNE_THRESHOLD {
            map.retain(|_, (w, _)| *w == window);
        }
        if !map.contains_key(key) && map.len() >= MAX_BUCKETS {
            return Err(DomainError::RateLimited("请求过于频繁，请稍后再试".to_string()));
        }
        let entry = map.entry(key.to_string()).or_insert((window, 0));
        if entry.0 != window {
            *entry = (window, 0);
        }
        entry.1 = entry.1.saturating_add(1);
        if entry.1 > self.limit_per_min {
            return Err(DomainError::RateLimited("请求过于频繁，请稍后再试".to_string()));
        }
        Ok(())
    }
}

#[async_trait]
impl RateLimiter for SlidingWindowRateLimiter {
    async fn check(&self, key: &str) -> DomainResult<()> {
        self.check_inner(key, now_unix_secs() / 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prunes_stale_windows_and_enforces_bucket_cap() {
        let limiter = SlidingWindowRateLimiter::new(20);
        for i in 0..PRUNE_THRESHOLD {
            limiter.check_at_window(&format!("old-{i}"), 100).unwrap();
        }
        assert_eq!(limiter.buckets.lock().unwrap().len(), PRUNE_THRESHOLD);
        limiter.check_at_window("fresh-ip", 101).unwrap();
        assert_eq!(limiter.buckets.lock().unwrap().len(), 1);

        {
            let mut map = limiter.buckets.lock().unwrap();
            for i in 0..MAX_BUCKETS {
                map.insert(format!("cap-{i}"), (101, 1));
            }
        }
        assert!(matches!(
            limiter.check_at_window("overflow-ip", 101),
            Err(DomainError::RateLimited(_))
        ));
    }
}
