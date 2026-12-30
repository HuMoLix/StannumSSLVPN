use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerHiInfo {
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

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseCheckInfo {
    pub has_update: bool,
    pub current_version: String,
    pub latest_version: String,
    pub min_client_version: String,
    pub force_update: bool,
    pub message: String,
}
