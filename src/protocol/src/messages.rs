use serde::{Deserialize, Serialize};

pub const STANNUM_SERVER_SERVICE: &str = "Stannum-SSLVPN";
pub const STANNUM_PROTOCOL_NAME: &str = "STP-1";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerHiResponse {
    pub service: String,
    pub protocol: String,
    pub protocol_version: u8,
    pub server_version: String,
    pub min_client_version: String,
    pub latest_client_version: String,
    pub transports: Vec<String>,
    pub server_name: String,
    pub server_time_unix: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AuthMode {
    AuthOnly,
    Tunnel,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerHello {
    pub protocol_version: u8,
    pub server_nonce: [u8; 32],
    pub server_name: String,
    pub padding_supported: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthRequest {
    pub username: String,
    pub machine_id: String,
    pub requested_mtu: u16,
    pub mode: AuthMode,
    pub client_nonce: [u8; 32],
    pub auth_proof: [u8; 32],
    pub enable_padding: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TunnelAssignConfig {
    pub virtual_ip: String,
    pub prefix_len: u8,
    pub gateway_ip: String,
    pub dns_servers: Vec<String>,
    pub mtu: u16,
    pub routes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthResponse {
    pub ok: bool,
    pub error: Option<String>,
    pub server_proof: Option<[u8; 32]>,
    pub session_id: String,
    pub role: String,
    pub unlimited_traffic: bool,
    pub remaining_bytes: u64,
    pub days_remaining: i32,
    pub expires_at: String,
    pub bound_device_count: u32,
    pub max_device_count: u32,
    pub unbind_quota: u32,
    pub unbind_remaining: u32,
    pub speed_limit_mbps: Option<u32>,
    pub tunnel: Option<TunnelAssignConfig>,
}

impl AuthResponse {
    pub fn rejected(message: impl Into<String>) -> Self {
        Self {
            ok: false,
            error: Some(message.into()),
            server_proof: None,
            session_id: String::new(),
            role: String::new(),
            unlimited_traffic: false,
            remaining_bytes: 0,
            days_remaining: 0,
            expires_at: String::new(),
            bound_device_count: 0,
            max_device_count: 0,
            unbind_quota: 0,
            unbind_remaining: 0,
            speed_limit_mbps: None,
            tunnel: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuotaSyncPayload {
    pub remaining_bytes: u64,
    pub unlimited: bool,
    pub speed_limit_mbps: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReasonPayload {
    pub reason: String,
}
