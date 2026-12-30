use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceBinding {
    pub username: String,
    pub machine_id: String,
    pub bound: bool,
    pub last_seen_at: String,
}
