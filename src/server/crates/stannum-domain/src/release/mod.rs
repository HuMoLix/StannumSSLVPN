use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClientVersionContext {
    pub fp: String,
    pub client_version: String,
    pub protocol_version: Option<u8>,
    pub timestamp_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerHiInfo {
    pub service: String,
    pub protocol: String,
    pub protocol_version: u8,
    pub server_version: String,
    pub min_client_version: String,
    pub latest_client_version: String,
    pub required_client_version: String,
    pub transports: Vec<String>,
    pub server_name: String,
    pub server_time_ms: u64,
    pub update_available: bool,
    pub force_update: bool,
    pub force_update_reason: Option<String>,
    pub update_message: Option<String>,
    pub clock_skew_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseCheckInfo {
    pub has_update: bool,
    pub current_version: String,
    pub latest_version: String,
    pub min_client_version: String,
    pub protocol_version: u8,
    pub force_update: bool,
    pub force_update_reason: Option<String>,
    pub message: String,
}
