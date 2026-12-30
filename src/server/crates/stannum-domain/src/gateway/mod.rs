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
    pub server_version: String,
    pub uptime_secs: u64,
    pub tun_enabled: bool,
    pub cert_sha256: String,
}
