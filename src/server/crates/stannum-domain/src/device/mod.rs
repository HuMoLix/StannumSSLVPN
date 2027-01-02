use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceBinding {
    pub username: String,
    pub machine_id: String,
    pub bound: bool,
    pub last_seen_at: String,
}

/// Deterministic device record stored inside `users.devices_json`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct UserDeviceRecord {
    pub device_name: String,
    pub login_ip: String,
    pub is_actived: bool,
    pub is_banned: bool,
    pub device_hash: String,
    #[serde(default)]
    pub bound_at: String,
    #[serde(default)]
    pub last_seen_at: String,
}
