use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SessionStatus {
    Active,
    Closed,
    Kicked,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionRecord {
    pub session_id: String,
    pub username: String,
    pub virtual_ip: String,
    pub transport: String,
    pub status: SessionStatus,
    pub rx_bytes: u64,
    pub tx_bytes: u64,
    pub connected_at_unix: u64,
    pub last_active_unix: u64,
}
