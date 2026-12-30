use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditLogEntry {
    pub id: String,
    pub time: String,
    pub operator: String,
    pub action: String,
    pub target: String,
    pub detail: String,
}
