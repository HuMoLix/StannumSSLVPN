use std::collections::HashMap;
use std::net::Ipv4Addr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};

use bytes::Bytes;
use serde::Serialize;
use stannum_protocol::{ControlFrame, TokenBucket};
use tokio::sync::mpsc;

pub struct SessionHandle {
    pub session_id: String,
    pub username: String,
    pub virtual_ip: Ipv4Addr,
    pub transport_name: &'static str,
    pub tx_packet: mpsc::Sender<Bytes>,
    pub tx_control: mpsc::Sender<ControlFrame>,
    pub rx_bytes: AtomicU64,
    pub tx_bytes: AtomicU64,
    pub rate_limiter: Arc<TokenBucket>,
    pub connected_at_unix: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionSnapshot {
    pub session_id: String,
    pub username: String,
    pub virtual_ip: String,
    pub transport: String,
    pub rx_bytes: u64,
    pub tx_bytes: u64,
    pub connected_at_unix: u64,
}

impl SessionHandle {
    pub fn snapshot(&self) -> SessionSnapshot {
        SessionSnapshot {
            session_id: self.session_id.clone(),
            username: self.username.clone(),
            virtual_ip: self.virtual_ip.to_string(),
            transport: self.transport_name.to_string(),
            rx_bytes: self.rx_bytes.load(Ordering::Relaxed),
            tx_bytes: self.tx_bytes.load(Ordering::Relaxed),
            connected_at_unix: self.connected_at_unix,
        }
    }
}

pub struct SessionRegistry {
    by_id: RwLock<HashMap<String, Arc<SessionHandle>>>,
    by_ip: RwLock<HashMap<Ipv4Addr, Arc<SessionHandle>>>,
    seq: AtomicU64,
}

impl Default for SessionRegistry {
    fn default() -> Self {
        Self {
            by_id: RwLock::new(HashMap::new()),
            by_ip: RwLock::new(HashMap::new()),
            seq: AtomicU64::new(1),
        }
    }
}

impl SessionRegistry {
    pub fn next_session_id(&self) -> String {
        let id = self.seq.fetch_add(1, Ordering::Relaxed);
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        format!("sess-{ts}-{id}")
    }

    pub fn register(&self, handle: Arc<SessionHandle>) {
        if let Ok(mut by_id) = self.by_id.write() {
            by_id.insert(handle.session_id.clone(), handle.clone());
        }
        if let Ok(mut by_ip) = self.by_ip.write() {
            by_ip.insert(handle.virtual_ip, handle);
        }
    }

    pub fn remove(&self, session_id: &str) {
        let removed = self
            .by_id
            .write()
            .ok()
            .and_then(|mut map| map.remove(session_id));
        if let Some(handle) = removed {
            if let Ok(mut by_ip) = self.by_ip.write() {
                if by_ip
                    .get(&handle.virtual_ip)
                    .is_some_and(|h| h.session_id == session_id)
                {
                    by_ip.remove(&handle.virtual_ip);
                }
            }
        }
    }

    pub fn get_by_ip(&self, ip: Ipv4Addr) -> Option<Arc<SessionHandle>> {
        self.by_ip.read().ok().and_then(|map| map.get(&ip).cloned())
    }

    pub fn count(&self) -> usize {
        self.by_id.read().map(|m| m.len()).unwrap_or(0)
    }

    pub fn list_snapshots(&self) -> Vec<SessionSnapshot> {
        self.by_id
            .read()
            .map(|m| m.values().map(|h| h.snapshot()).collect())
            .unwrap_or_default()
    }

    pub async fn kick_user(&self, username: &str, reason: &str) -> usize {
        let targets: Vec<Arc<SessionHandle>> = self
            .by_id
            .read()
            .map(|m| {
                m.values()
                    .filter(|h| h.username == username)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        let count = targets.len();
        for handle in targets {
            let _ = handle
                .tx_control
                .send(ControlFrame::Kick(reason.to_string()))
                .await;
        }
        count
    }

    pub async fn kick_session(&self, session_id: &str, reason: &str) -> bool {
        let target = self
            .by_id
            .read()
            .ok()
            .and_then(|m| m.get(session_id).cloned());
        if let Some(handle) = target {
            let _ = handle
                .tx_control
                .send(ControlFrame::Kick(reason.to_string()))
                .await;
            true
        } else {
            false
        }
    }
}
