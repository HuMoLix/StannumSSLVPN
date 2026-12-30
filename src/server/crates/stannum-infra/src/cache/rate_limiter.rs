use std::collections::HashMap;
use std::sync::Mutex;

use async_trait::async_trait;
use stannum_app::RateLimiter;
use stannum_domain::{now_unix_secs, DomainError, DomainResult};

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
}

#[async_trait]
impl RateLimiter for SlidingWindowRateLimiter {
    async fn check(&self, key: &str) -> DomainResult<()> {
        let window = now_unix_secs() / 60;
        let mut map = self
            .buckets
            .lock()
            .map_err(|_| DomainError::Internal("rate limiter lock poisoned".to_string()))?;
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
