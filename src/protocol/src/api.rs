use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const HEADER_SERVER_MARKER: &str = "x-stannum-server";
pub const HEADER_TIMESTAMP: &str = "x-stannum-timestamp";
pub const HEADER_CLIENT_FP: &str = "x-stannum-fp";
pub const HEADER_CLIENT_VERSION: &str = "x-stannum-client-version";
pub const HEADER_PROTOCOL_VERSION: &str = "x-stannum-protocol-version";
pub const HEADER_NONCE: &str = "x-stannum-nonce";
pub const HEADER_CB_SIG: &str = "x-stannum-cb-sig";
pub const HEADER_ENVELOPE_ALG: &str = "x-stannum-enc";
pub const HEADER_ENVELOPE_EPK: &str = "x-stannum-epk";
pub const HEADER_ENVELOPE_AAD_TAG: &str = "x-stannum-aad-tag";
pub const DEFAULT_TIMESTAMP_TOLERANCE_SECS: i64 = 300;
pub const DEFAULT_TIMESTAMP_TOLERANCE_MS: i64 = DEFAULT_TIMESTAMP_TOLERANCE_SECS * 1000;

/// Returns the current Unix epoch timestamp in milliseconds (13 digits).
pub fn now_unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ApiStatus {
    Success,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiResponse<T> {
    pub status: ApiStatus,
    pub code: u16,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<T>,
    pub timestamp: u64,
}

impl<T> ApiResponse<T> {
    pub fn ok(data: T) -> Self {
        Self {
            status: ApiStatus::Success,
            code: 200,
            message: None,
            error_code: None,
            data: Some(data),
            timestamp: now_unix_ms(),
        }
    }

    pub fn created(data: T) -> Self {
        Self {
            status: ApiStatus::Success,
            code: 201,
            message: None,
            error_code: None,
            data: Some(data),
            timestamp: now_unix_ms(),
        }
    }

    pub fn error_with_data(
        code: u16,
        error_code: impl Into<String>,
        message: impl Into<String>,
        data: T,
    ) -> Self {
        Self {
            status: ApiStatus::Error,
            code,
            message: Some(message.into()),
            error_code: Some(error_code.into()),
            data: Some(data),
            timestamp: now_unix_ms(),
        }
    }
}

impl ApiResponse<Value> {
    pub fn error(
        code: u16,
        error_code: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            status: ApiStatus::Error,
            code,
            message: Some(message.into()),
            error_code: Some(error_code.into()),
            data: None,
            timestamp: now_unix_ms(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ForceUpdateReason {
    ProtocolMismatch,
    VersionTooOld,
    PolicyRequired,
}

impl ForceUpdateReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ProtocolMismatch => "protocol_mismatch",
            Self::VersionTooOld => "version_too_old",
            Self::PolicyRequired => "policy_required",
        }
    }

    pub fn from_code(raw: &str) -> Option<Self> {
        match raw {
            "protocol_mismatch" => Some(Self::ProtocolMismatch),
            "version_too_old" => Some(Self::VersionTooOld),
            "policy_required" => Some(Self::PolicyRequired),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerHiResponse {
    pub service: String,
    pub protocol: String,
    pub protocol_version: u8,
    pub server_version: String,
    pub min_client_version: String,
    pub latest_client_version: String,
    pub required_client_version: String,
    pub transports: Vec<String>,
    pub server_name: String,
    pub server_time_ms: u64,
    pub update_available: bool,
    pub force_update: bool,
    pub force_update_reason: Option<ForceUpdateReason>,
    pub update_message: Option<String>,
    pub clock_skew_ms: i64,
    pub api_enc_pubkey: String,
    pub api_enc_alg: String,
    pub spki_sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerUpdateVersionResponse {
    pub required_client_version: String,
    pub latest_client_version: String,
    pub min_client_version: String,
    pub server_version: String,
    pub protocol_version: u8,
    pub download_available: bool,
    pub sha256: Option<String>,
    pub file_size: Option<u64>,
    pub release_notes: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheckResponse {
    pub has_update: bool,
    pub current_version: String,
    pub latest_version: String,
    pub min_client_version: String,
    pub protocol_version: u8,
    pub force_update: bool,
    pub force_update_reason: Option<ForceUpdateReason>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoginBody {
    pub username: String,
    pub password: String,
    #[serde(default)]
    pub machine_id: Option<String>,
    #[serde(default)]
    pub device_name: Option<String>,
    #[serde(default)]
    pub totp_code: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegisterBody {
    pub username: String,
    pub password: String,
    pub activation_code: String,
    #[serde(default)]
    pub device_hash: Option<String>,
    #[serde(default)]
    pub device_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RefreshBody {
    pub refresh_token: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogoutBody {
    #[serde(default)]
    pub refresh_token: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangePasswordBody {
    #[serde(default)]
    pub current_password: String,
    pub new_password: String,
    #[serde(default)]
    pub confirm_password: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserSummaryDto {
    pub username: String,
    pub role: String,
    pub unlimited: bool,
    pub remaining_bytes: i128,
    pub days_remaining: i32,
    pub expires_at: String,
    pub speed_limit_mbs: Option<u32>,
    #[serde(default)]
    pub speed_limit_override_mbs: Option<u32>,
    #[serde(default)]
    pub role_default_speed_mbs: Option<u32>,
    pub bound_device_count: u32,
    pub max_device_count: u32,
    pub unbind_quota: u32,
    pub unbind_remaining: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoginResponseDto {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_in_secs: u64,
    pub user: UserSummaryDto,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnbindResultDto {
    pub unbind_remaining: u32,
    pub unbind_quota: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KickResultDto {
    pub target: String,
    pub kicked: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeletedDto {
    pub deleted: String,
}
