use std::time::Duration;

use tokio::sync::Mutex;
use tokio::time::{sleep, Instant};

struct BucketState {
    tokens: f64,
    last_refill: Instant,
}

/// Async token-bucket rate limiter (MB/s -> bytes/sec, 1 MB = 1,048,576 bytes).
/// `None` (or `Some(0)`) disables limiting (Unlimited).
pub struct TokenBucket {
    bytes_per_sec: Option<f64>,
    burst: f64,
    state: Mutex<BucketState>,
}

impl TokenBucket {
    pub fn from_mbytes_per_sec(mbs: Option<u32>) -> Self {
        let bytes_per_sec = mbs.filter(|&m| m > 0).map(|m| (m as f64) * 1_048_576.0);
        let burst = bytes_per_sec
            .map(|bps| (bps * 0.25).max(16_384.0))
            .unwrap_or(0.0);
        Self {
            bytes_per_sec,
            burst,
            state: Mutex::new(BucketState {
                tokens: burst,
                last_refill: Instant::now(),
            }),
        }
    }

    pub async fn consume(&self, bytes: usize) {
        let Some(bps) = self.bytes_per_sec else {
            return;
        };
        if bytes == 0 {
            return;
        }
        let cost = bytes as f64;
        loop {
            let wait = {
                let mut st = self.state.lock().await;
                let now = Instant::now();
                let elapsed = now.duration_since(st.last_refill).as_secs_f64();
                st.last_refill = now;
                st.tokens = (st.tokens + elapsed * bps).min(self.burst);
                if st.tokens >= cost {
                    st.tokens -= cost;
                    return;
                }
                let deficit = cost - st.tokens;
                st.tokens = 0.0;
                Duration::from_secs_f64((deficit / bps).max(0.001))
            };
            sleep(wait).await;
        }
    }
}
