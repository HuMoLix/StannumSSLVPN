use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ConnectionStatus {
    Offline,
    Connecting,
    Online,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SplitMode {
    Split,
    Global,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CloseAction {
    Tray,
    Exit,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GatewayOption {
    pub host: String,
    pub label: String,
    pub rtt_ms: u32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrafficSample {
    pub up_kbps: f64,
    pub down_kbps: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionInfo {
    pub status: ConnectionStatus,
    pub server_address: String,
    pub virtual_ip: String,
    pub username: String,
    pub uptime_sec: u64,
    pub rtt_ms: Option<u32>,
    pub protocol: String,
    pub mtu: u16,
    pub packet_loss_pct: Option<f64>,
    pub dns_server: String,
    pub route_count: u32,
    pub up_bytes: u64,
    pub down_bytes: u64,
    pub up_kbps: f64,
    pub down_kbps: f64,
    pub history: Vec<TrafficSample>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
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
pub struct AppSettings {
    pub auto_start: bool,
    pub auto_reconnect: bool,
    pub close_action: CloseAction,
    pub split_mode: SplitMode,
    pub network_optimize_mtu: bool,
    pub tls_verify: bool,
    pub debug_mode: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            auto_start: false,
            auto_reconnect: true,
            close_action: CloseAction::Tray,
            split_mode: SplitMode::Split,
            network_optimize_mtu: false,
            tls_verify: true,
            debug_mode: false,
        }
    }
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
pub struct LoginPrefs {
    pub saved_server: String,
    pub saved_account: String,
    pub remember_password: bool,
    pub auto_login: bool,
    pub agreed_terms: bool,
    pub server_history: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoginRequest {
    pub server: String,
    pub account: String,
    pub password: String,
    pub remember_password: bool,
    pub auto_login: bool,
    pub agreed_terms: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegisterRequest {
    pub server: String,
    pub account: String,
    pub activation_code: String,
    pub agreed_terms: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangePasswordRequest {
    pub current_password: String,
    pub new_password: String,
    pub confirm_password: String,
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
}
