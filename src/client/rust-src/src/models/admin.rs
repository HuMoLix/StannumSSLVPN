use serde::{Deserialize, Serialize};

pub const INFINITE_DURATION_THRESHOLD_DAYS: i32 = 1000 * 365;
pub const INFINITE_TRAFFIC_THRESHOLD_BYTES: i128 = 1000 * 1024 * 1024 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AdminLicenseStatus {
    Unused,
    Used,
    Revoked,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminLicenseItem {
    pub code: String,
    pub duration_days: u32,
    pub quota_gb: u32,
    #[serde(default)]
    pub unlimited_duration: bool,
    #[serde(default)]
    pub unlimited_traffic: bool,
    pub status: AdminLicenseStatus,
    pub used_by: Option<String>,
    #[serde(default)]
    pub used_at: Option<String>,
    #[serde(default)]
    pub revoked_at: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminUserDevice {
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AdminUserStatus {
    Active,
    Disabled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminUserItem {
    pub username: String,
    pub role: String,
    pub status: AdminUserStatus,
    pub online: bool,
    pub virtual_ip: String,
    pub expires_at: String,
    pub days_remaining: i32,
    pub remaining_bytes: i128,
    #[serde(default)]
    pub unlimited: bool,
    #[serde(default)]
    pub speed_limit_mbs: Option<u32>,
    #[serde(default)]
    pub speed_limit_override_mbs: Option<u32>,
    #[serde(default)]
    pub role_default_speed_mbs: Option<u32>,
    #[serde(default)]
    pub unbind_quota: u32,
    pub bound_device_count: u32,
    pub max_device_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminUserDetail {
    pub user: AdminUserItem,
    pub devices: Vec<AdminUserDevice>,
    pub licenses: Vec<AdminLicenseItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminSystemInfo {
    pub gateway_host: String,
    pub protocol: String,
    pub uptime_text: String,
    pub cpu_usage_pct: f64,
    pub memory_used_mb: u32,
    pub memory_total_mb: u32,
    pub online_tunnels: u32,
    pub peak_tunnels: u32,
    pub total_up_kbps: f64,
    pub total_down_kbps: f64,
    pub today_up_bytes: u64,
    pub today_down_bytes: u64,
    #[serde(default)]
    pub dns_servers: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrafficPoint {
    pub ts_unix: u64,
    pub rx_bytes: u64,
    pub tx_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClientTrafficShare {
    pub username: String,
    pub machine_id: String,
    pub device_name: String,
    pub rx_bytes: u64,
    pub tx_bytes: u64,
    pub total_bytes: u64,
    pub share_pct: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrafficAnalytics {
    pub range: String,
    pub bucket_secs: u64,
    pub total_rx_bytes: u64,
    pub total_tx_bytes: u64,
    pub points: Vec<TrafficPoint>,
    pub top_clients: Vec<ClientTrafficShare>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminAuditEntry {
    pub id: String,
    pub time: String,
    pub operator: String,
    pub action: String,
    pub target: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminSnapshot {
    pub operator: String,
    pub operator_role: String,
    pub licenses: Vec<AdminLicenseItem>,
    pub users: Vec<AdminUserItem>,
    pub system: AdminSystemInfo,
    pub audit_logs: Vec<AdminAuditEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GenerateLicensesRequest {
    pub count: u32,
    pub duration_days: u32,
    pub quota_gb: u32,
    #[serde(default)]
    pub unlimited_duration: bool,
    #[serde(default)]
    pub unlimited_traffic: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EditUserRequest {
    pub username: String,
    #[serde(default)]
    pub new_password: Option<String>,
    #[serde(default)]
    pub days_remaining: Option<i32>,
    pub role: String,
    /// `None` = unchanged, `Some(-1)` = follow role default, `Some(0)` = Unlimited, `Some(n)` = MB/s.
    #[serde(default)]
    pub speed_limit_override_mbs: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResetUserRequest {
    pub reset_traffic: bool,
    pub reset_duration: bool,
    pub reset_devices: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BehaviorAuditItem {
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
    pub records: Vec<BehaviorAuditItem>,
}
