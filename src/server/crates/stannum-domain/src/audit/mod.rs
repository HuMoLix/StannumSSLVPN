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

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BehaviorAuditRecord {
    pub id: i64,
    pub ts_unix: u64,
    pub time_text: String,
    pub username: String,
    pub machine_id: String,
    pub device_name: String,
    pub app_name: String,
    pub pid: u32,
    pub protocol: String,
    pub src_ip: String,
    pub dst_ip: String,
    pub rx_bytes: u64,
    pub tx_bytes: u64,
    pub cpu_pct: f64,
    pub mem_mb: u32,
    pub client_cpu_pct: f64,
    pub client_mem_used_mb: u32,
    pub client_mem_total_mb: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BehaviorAuditClientSummary {
    pub username: String,
    pub machine_id: String,
    pub device_name: String,
    pub online: bool,
    pub total_rx_bytes: u64,
    pub total_tx_bytes: u64,
    pub client_cpu_pct: f64,
    pub client_mem_used_mb: u32,
    pub client_mem_total_mb: u32,
    pub last_seen_unix: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BehaviorAuditResponse {
    pub range: String,
    pub total_records: u64,
    pub total_rx_bytes: u64,
    pub total_tx_bytes: u64,
    pub avg_cpu_pct: f64,
    pub avg_mem_mb: u32,
    pub clients: Vec<BehaviorAuditClientSummary>,
    pub records: Vec<BehaviorAuditRecord>,
}
