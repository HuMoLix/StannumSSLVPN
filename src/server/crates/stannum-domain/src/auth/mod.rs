use serde::{Deserialize, Serialize};

use crate::device::UserDeviceRecord;
use crate::rbac::effective_speed_limit_mbs;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum UserStatus {
    Active,
    Disabled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct User {
    pub username: String,
    #[serde(skip_serializing)]
    pub pw_key: [u8; 32],
    pub role: String,
    pub status: UserStatus,
    pub unlimited: bool,
    pub remaining_bytes: i128,
    pub days_remaining: i32,
    pub expires_at: String,
    /// Manual speed override in MB/s (`None` = follow role default, `Some(0)` = Unlimited).
    pub speed_limit_override_mbs: Option<u32>,
    pub max_device_count: u32,
    pub bound_device_count: u32,
    pub unbind_quota: u32,
    pub unbind_remaining: u32,
    #[serde(default)]
    pub devices: Vec<UserDeviceRecord>,
    pub totp_secret: Option<String>,
    pub created_at: String,
}

impl User {
    pub fn effective_speed_mbs(&self) -> Option<u32> {
        effective_speed_limit_mbs(&self.role, self.speed_limit_override_mbs)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TokenKind {
    Access,
    Refresh,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenClaims {
    pub jti: String,
    pub sub: String,
    pub role: String,
    pub kind: TokenKind,
    pub exp: u64,
    pub iat: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenPair {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_in_secs: u64,
}
