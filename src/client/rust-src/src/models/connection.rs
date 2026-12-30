use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ConnectionStatus {
    Offline,
    Connecting,
    Online,
    Disconnecting,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TunnelMode {
    #[serde(alias = "split")]
    Rule,
    Global,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ProxyMode {
    Direct,
    Proxy,
    Block,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSplitRule {
    pub id: String,
    pub name: String,
    pub applications: String,
    pub action: ProxyMode,
    pub enabled: bool,
}

pub fn default_tunnel_mode() -> TunnelMode {
    TunnelMode::Rule
}

pub fn default_split_default_action() -> ProxyMode {
    ProxyMode::Direct
}

pub fn default_split_rules() -> Vec<AppSplitRule> {
    vec![
        AppSplitRule {
            id: "rule-ssh-rdp".to_string(),
            name: "远程运维终端".to_string(),
            applications: "ssh.exe; mstsc.exe".to_string(),
            action: ProxyMode::Proxy,
            enabled: true,
        },
        AppSplitRule {
            id: "rule-im-direct".to_string(),
            name: "本地通讯软件".to_string(),
            applications: "WeChat.exe; QQ.exe".to_string(),
            action: ProxyMode::Direct,
            enabled: true,
        },
    ]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GatewayOption {
    pub host: String,
    pub label: String,
    pub rtt_ms: u32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrafficSample {
    pub up_kbps: f64,
    pub down_kbps: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionInfo {
    pub status: ConnectionStatus,
    pub server_address: String,
    pub virtual_ip: String,
    pub username: String,
    pub uptime_sec: u64,
    pub rtt_ms: Option<u32>,
    pub protocol: String,
    pub mtu: u16,
    pub packet_loss_pct: Option<f64>,
    pub dns_server: String,
    pub route_count: u32,
    pub up_bytes: u64,
    pub down_bytes: u64,
    #[serde(default)]
    pub remaining_bytes: u64,
    #[serde(default)]
    pub unlimited_traffic: bool,
    pub up_kbps: f64,
    pub down_kbps: f64,
    pub history: Vec<TrafficSample>,
}
