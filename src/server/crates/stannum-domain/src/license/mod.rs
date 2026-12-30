use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LicenseStatus {
    Unused,
    Used,
    Revoked,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct License {
    pub code: String,
    pub duration_days: u32,
    pub quota_gb: u32,
    pub speed_limit_enabled: bool,
    pub speed_limit_mbps: Option<u32>,
    pub status: LicenseStatus,
    pub used_by: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GenerateLicensesSpec {
    pub count: u32,
    pub duration_days: u32,
    pub quota_gb: u32,
    #[serde(default)]
    pub speed_limit_enabled: bool,
    #[serde(default)]
    pub speed_limit_mbps: Option<u32>,
}
