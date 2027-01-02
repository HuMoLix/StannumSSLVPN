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
    #[serde(default)]
    pub unlimited_duration: bool,
    #[serde(default)]
    pub unlimited_traffic: bool,
    pub status: LicenseStatus,
    pub used_by: Option<String>,
    #[serde(default)]
    pub used_at: Option<String>,
    #[serde(default)]
    pub revoked_at: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GenerateLicensesSpec {
    pub count: u32,
    #[serde(default)]
    pub duration_days: u32,
    #[serde(default)]
    pub quota_gb: u32,
    #[serde(default)]
    pub unlimited_duration: bool,
    #[serde(default)]
    pub unlimited_traffic: bool,
}
