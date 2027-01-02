use serde::{Deserialize, Serialize};

use super::auth::LoginPrefs;
use super::connection::{ConnectionInfo, GatewayOption};
use super::settings::{AppSettings, TrustedServerCert};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LicenseKeyRecord {
    pub index: u32,
    pub license_key: String,
    pub activated_at: String,
    pub duration: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileInfo {
    pub username: String,
    pub role: String,
    #[serde(default)]
    pub unlimited_access: bool,
    #[serde(default)]
    pub speed_limit_mbs: Option<u32>,
    pub activated_at: String,
    pub license_key_masked: String,
    pub license_key_full: String,
    pub expires_at: String,
    pub days_remaining: i32,
    pub bound_device_count: u32,
    pub max_device_count: u32,
    pub license_history: Vec<LicenseKeyRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceInfo {
    pub machine_id: String,
    pub bound: bool,
    pub unbind_remaining: u32,
    pub unbind_quota: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AboutInfo {
    pub app_name: String,
    pub version: String,
    pub build_date: String,
    pub build_hash: String,
    pub build_hash_short: String,
    pub os: String,
    pub arch: String,
    pub build_mode: String,
    pub runtime: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheckResult {
    pub has_update: bool,
    pub latest_version: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportLogResult {
    pub path: String,
    pub lines: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSnapshot {
    pub authenticated: bool,
    pub connection: ConnectionInfo,
    pub profile: ProfileInfo,
    pub settings: AppSettings,
    pub device: DeviceInfo,
    pub about: AboutInfo,
    pub login_prefs: LoginPrefs,
    pub gateways: Vec<GatewayOption>,
    #[serde(default)]
    pub trusted_servers: Vec<TrustedServerCert>,
}
