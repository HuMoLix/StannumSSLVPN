use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GatewayStatus {
    Healthy,
    Degraded,
    Offline,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GatewayNode {
    pub host: String,
    pub label: String,
    pub rtt_ms: u32,
    pub status: GatewayStatus,
    pub protocol: String,
    pub last_checked_unix: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GatewayMetrics {
    pub gateway_host: String,
    pub protocol: String,
    pub online_tunnels: u32,
    pub peak_tunnels: u32,
    pub total_rx_bytes: u64,
    pub total_tx_bytes: u64,
    pub total_up_kbps: f64,
    pub total_down_kbps: f64,
    pub cpu_usage_pct: f64,
    pub memory_used_mb: u64,
    pub memory_total_mb: u64,
    pub server_version: String,
    pub uptime_secs: u64,
    pub tun_enabled: bool,
    pub cert_sha256: String,
    #[serde(default)]
    pub spki_sha256: String,
    #[serde(default)]
    pub dns_servers: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrafficPoint {
    pub ts_unix: u64,
    pub rx_bytes: u64,
    pub tx_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClientTrafficShare {
    pub username: String,
    pub machine_id: String,
    pub device_name: String,
    pub rx_bytes: u64,
    pub tx_bytes: u64,
    pub total_bytes: u64,
    pub share_pct: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrafficAnalytics {
    pub range: String,
    pub bucket_secs: u64,
    pub total_rx_bytes: u64,
    pub total_tx_bytes: u64,
    pub points: Vec<TrafficPoint>,
    pub top_clients: Vec<ClientTrafficShare>,
}
