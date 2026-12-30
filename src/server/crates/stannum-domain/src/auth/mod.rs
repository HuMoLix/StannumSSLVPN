use serde::{Deserialize, Serialize};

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
    pub remaining_bytes: u64,
    pub days_remaining: i32,
    pub expires_at: String,
    pub speed_limit_mbps: Option<u32>,
    pub max_device_count: u32,
    pub bound_device_count: u32,
    pub unbind_quota: u32,
    pub unbind_remaining: u32,
    pub totp_secret: Option<String>,
    pub created_at: String,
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
