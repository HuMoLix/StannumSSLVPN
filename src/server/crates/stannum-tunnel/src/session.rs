use std::collections::HashMap;
use std::net::Ipv4Addr;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};

use bytes::Bytes;
use serde::Serialize;
use stannum_protocol::{ControlFrame, TokenBucket};
use tokio::sync::mpsc;

pub struct SessionHandle {
    pub session_id: String,
    pub username: String,
    pub machine_id: String,
    pub virtual_ip: Ipv4Addr,
    pub transport_name: &'static str,
    pub tx_packet: mpsc::Sender<Bytes>,
    pub tx_control: mpsc::Sender<ControlFrame>,
    pub rx_bytes: AtomicU64,
    pub tx_bytes: AtomicU64,
    pub last_sampled_rx: AtomicU64,
    pub last_sampled_tx: AtomicU64,
    pub client_cpu_tenths: AtomicU32,
    pub client_mem_used_mb: AtomicU32,
    pub client_mem_total_mb: AtomicU32,
    pub rate_limiter: Arc<TokenBucket>,
    pub connected_at_unix: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionSnapshot {
    pub session_id: String,
    pub username: String,
    pub machine_id: String,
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
            machine_id: self.machine_id.clone(),
            virtual_ip: self.virtual_ip.to_string(),
            transport: self.transport_name.to_string(),
            rx_bytes: self.rx_bytes.load(Ordering::Relaxed),
            tx_bytes: self.tx_bytes.load(Ordering::Relaxed),
            connected_at_unix: self.connected_at_unix,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct DailyTrafficState {
    day_index: u64,
    closed_rx_bytes: u64,
    closed_tx_bytes: u64,
    peak_tunnels: u32,
}

fn current_day_index() -> u64 {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    // Roll daily counters at UTC+8 midnight to match operator console expectations.
    (now.saturating_add(8 * 3600)) / 86_400
}

impl DailyTrafficState {
    fn new() -> Self {
        Self {
            day_index: current_day_index(),
            closed_rx_bytes: 0,
            closed_tx_bytes: 0,
            peak_tunnels: 0,
        }
    }

    fn roll_if_needed(&mut self) {
        let today = current_day_index();
        if self.day_index != today {
            self.day_index = today;
            self.closed_rx_bytes = 0;
            self.closed_tx_bytes = 0;
            self.peak_tunnels = 0;
        }
    }
}

pub struct SessionRegistry {
    by_id: RwLock<HashMap<String, Arc<SessionHandle>>>,
    by_ip: RwLock<HashMap<Ipv4Addr, Arc<SessionHandle>>>,
    seq: AtomicU64,
    wg_index: AtomicU32,
    daily: Mutex<DailyTrafficState>,
    closed_deltas: Mutex<Vec<(String, String, u64, u64)>>,
}

impl Default for SessionRegistry {
    fn default() -> Self {
        Self {
            by_id: RwLock::new(HashMap::new()),
            by_ip: RwLock::new(HashMap::new()),
            seq: AtomicU64::new(1),
            wg_index: AtomicU32::new(1),
            daily: Mutex::new(DailyTrafficState::new()),
            closed_deltas: Mutex::new(Vec::new()),
        }
    }
}

impl SessionRegistry {
    pub fn next_wg_index(&self) -> u32 {
        self.wg_index.fetch_add(1, Ordering::Relaxed)
    }

    pub fn next_session_id(&self) -> String {
        let id = self.seq.fetch_add(1, Ordering::Relaxed);
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        format!("sess-{ts}-{id}")
    }

    pub fn register(&self, handle: Arc<SessionHandle>) {
        let online = {
            let mut count = 0usize;
            if let Ok(mut by_id) = self.by_id.write() {
                by_id.insert(handle.session_id.clone(), handle.clone());
                count = by_id.len();
            }
            if let Ok(mut by_ip) = self.by_ip.write() {
                by_ip.insert(handle.virtual_ip, handle);
            }
            count as u32
        };
        if let Ok(mut daily) = self.daily.lock() {
            daily.roll_if_needed();
            daily.peak_tunnels = daily.peak_tunnels.max(online);
        }
    }

    pub fn remove(&self, session_id: &str) {
        let removed = self
            .by_id
            .write()
            .ok()
            .and_then(|mut map| map.remove(session_id));
        if let Some(handle) = removed {
            let rx = handle.rx_bytes.load(Ordering::Relaxed);
            let tx = handle.tx_bytes.load(Ordering::Relaxed);
            let prev_rx = handle.last_sampled_rx.swap(rx, Ordering::Relaxed);
            let prev_tx = handle.last_sampled_tx.swap(tx, Ordering::Relaxed);
            let delta_rx = rx.saturating_sub(prev_rx);
            let delta_tx = tx.saturating_sub(prev_tx);
            if let Ok(mut daily) = self.daily.lock() {
                daily.roll_if_needed();
                daily.closed_rx_bytes = daily.closed_rx_bytes.saturating_add(rx);
                daily.closed_tx_bytes = daily.closed_tx_bytes.saturating_add(tx);
            }
            if delta_rx > 0 || delta_tx > 0 {
                if let Ok(mut deltas) = self.closed_deltas.lock() {
                    deltas.push((
                        handle.username.clone(),
                        handle.machine_id.clone(),
                        delta_rx,
                        delta_tx,
                    ));
                }
            }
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

    /// Returns `(online_count, peak_tunnels_today, total_rx_bytes_today, total_tx_bytes_today)`.
    pub fn daily_totals(&self) -> (u32, u32, u64, u64) {
        let (online, active_rx, active_tx) = self
            .by_id
            .read()
            .map(|map| {
                let mut rx = 0u64;
                let mut tx = 0u64;
                for h in map.values() {
                    rx = rx.saturating_add(h.rx_bytes.load(Ordering::Relaxed));
                    tx = tx.saturating_add(h.tx_bytes.load(Ordering::Relaxed));
                }
                (map.len() as u32, rx, tx)
            })
            .unwrap_or((0, 0, 0));
        if let Ok(mut daily) = self.daily.lock() {
            daily.roll_if_needed();
            daily.peak_tunnels = daily.peak_tunnels.max(online);
            (
                online,
                daily.peak_tunnels,
                daily.closed_rx_bytes.saturating_add(active_rx),
                daily.closed_tx_bytes.saturating_add(active_tx),
            )
        } else {
            (online, online, active_rx, active_tx)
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

    pub fn active_user_devices(&self) -> Vec<(String, String)> {
        self.by_id
            .read()
            .map(|m| {
                m.values()
                    .map(|h| (h.username.clone(), h.machine_id.clone()))
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn client_telemetry_snapshots(&self) -> Vec<(String, String, f64, u32, u32)> {
        self.by_id
            .read()
            .map(|m| {
                m.values()
                    .map(|h| {
                        (
                            h.username.clone(),
                            h.machine_id.clone(),
                            h.client_cpu_tenths.load(Ordering::Relaxed) as f64 / 10.0,
                            h.client_mem_used_mb.load(Ordering::Relaxed),
                            h.client_mem_total_mb.load(Ordering::Relaxed),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Drains incremental `(username, machine_id, delta_rx, delta_tx)` across both live and
    /// recently closed sessions with zero double-counting.
    pub fn drain_traffic_deltas(&self) -> Vec<(String, String, u64, u64)> {
        let mut out = self
            .closed_deltas
            .lock()
            .map(|mut g| std::mem::take(&mut *g))
            .unwrap_or_default();
        if let Ok(map) = self.by_id.read() {
            for handle in map.values() {
                let rx = handle.rx_bytes.load(Ordering::Relaxed);
                let tx = handle.tx_bytes.load(Ordering::Relaxed);
                let prev_rx = handle.last_sampled_rx.swap(rx, Ordering::Relaxed);
                let prev_tx = handle.last_sampled_tx.swap(tx, Ordering::Relaxed);
                let drx = rx.saturating_sub(prev_rx);
                let dtx = tx.saturating_sub(prev_tx);
                if drx > 0 || dtx > 0 {
                    out.push((
                        handle.username.clone(),
                        handle.machine_id.clone(),
                        drx,
                        dtx,
                    ));
                }
            }
        }
        out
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
