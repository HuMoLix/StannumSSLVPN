use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, RwLock};

use stannum_app::AppServices;
use stannum_infra::{Database, ServerConfig};
use stannum_protocol::ServerEnvelopeKeypair;
use stannum_tunnel::init::InitReport;

const NONCE_SHARDS: usize = 16;
const NONCE_SHARD_PRUNE_THRESHOLD: usize = 2048;
const NONCE_GLOBAL_MAX_ENTRIES: usize = 200_000;

/// Per-connection TLS 1.3 RFC 5705/9266 exporter material injected into Axum request extensions.
#[derive(Debug, Clone, Copy)]
pub struct TlsChannelBinding(pub [u8; 32]);

/// Bounded 16-shard nonce replay cache guarding all `/api/v1/*` endpoints.
pub struct NonceReplayCache {
    shards: Vec<Mutex<HashMap<String, u64>>>,
    total_entries: AtomicUsize,
}

impl Default for NonceReplayCache {
    fn default() -> Self {
        let mut shards = Vec::with_capacity(NONCE_SHARDS);
        for _ in 0..NONCE_SHARDS {
            shards.push(Mutex::new(HashMap::new()));
        }
        Self {
            shards,
            total_entries: AtomicUsize::new(0),
        }
    }
}

impl NonceReplayCache {
    fn shard_index(nonce: &str) -> usize {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for &b in nonce.as_bytes() {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
        (h as usize) & (NONCE_SHARDS - 1)
    }

    /// Records `nonce` if unseen/expired. Returns `false` if replayed or capacity is saturated.
    pub fn check_and_record(&self, nonce: &str, now_ms: u64, ttl_ms: u64) -> bool {
        let idx = Self::shard_index(nonce);
        let Ok(mut map) = self.shards[idx].lock() else {
            return false;
        };

        if map.len() >= NONCE_SHARD_PRUNE_THRESHOLD {
            let before = map.len();
            map.retain(|_, &mut exp| exp > now_ms);
            let removed = before.saturating_sub(map.len());
            if removed > 0 {
                self.total_entries.fetch_sub(removed, Ordering::Relaxed);
            }
        }

        if let Some(&exp) = map.get(nonce) {
            if exp > now_ms {
                return false;
            }
        } else if self.total_entries.load(Ordering::Relaxed) >= NONCE_GLOBAL_MAX_ENTRIES {
            let before = map.len();
            map.retain(|_, &mut exp| exp > now_ms);
            let removed = before.saturating_sub(map.len());
            if removed > 0 {
                self.total_entries.fetch_sub(removed, Ordering::Relaxed);
            }
            if self.total_entries.load(Ordering::Relaxed) >= NONCE_GLOBAL_MAX_ENTRIES {
                return false;
            }
        }

        let existed = map.insert(nonce.to_string(), now_ms.saturating_add(ttl_ms)).is_some();
        if !existed {
            self.total_entries.fetch_add(1, Ordering::Relaxed);
        }
        true
    }
}

#[derive(Clone)]
pub struct ApiState {
    pub config: Arc<ServerConfig>,
    pub services: Arc<AppServices>,
    pub db: Arc<Database>,
    pub init_report: Option<Arc<InitReport>>,
    pub envelope_keys: Arc<ServerEnvelopeKeypair>,
    pub nonce_cache: Arc<NonceReplayCache>,
    pub spki_sha256_hex: Arc<RwLock<String>>,
}

impl ApiState {
    pub fn set_spki_sha256_hex(&self, hex: String) {
        if let Ok(mut guard) = self.spki_sha256_hex.write() {
            *guard = hex;
        }
    }

    pub fn current_spki_sha256_hex(&self) -> String {
        self.spki_sha256_hex
            .read()
            .map(|g| g.clone())
            .unwrap_or_default()
    }
}
