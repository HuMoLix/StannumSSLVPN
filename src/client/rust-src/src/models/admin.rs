use serde::{Deserialize, Serialize};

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
    pub speed_limit_enabled: bool,
    #[serde(default)]
    pub speed_limit_mbps: Option<u32>,
    pub status: AdminLicenseStatus,
    pub used_by: Option<String>,
    pub created_at: String,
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
    pub remaining_bytes: u64,
    #[serde(default)]
    pub unlimited: bool,
    #[serde(default)]
    pub unbind_quota: u32,
    pub bound_device_count: u32,
    pub max_device_count: u32,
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
    pub speed_limit_enabled: bool,
    #[serde(default)]
    pub speed_limit_mbps: Option<u32>,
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
}
