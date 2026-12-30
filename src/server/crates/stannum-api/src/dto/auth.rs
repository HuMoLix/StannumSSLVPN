use serde::{Deserialize, Serialize};
use stannum_domain::{TokenPair, User};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoginBody {
    pub username: String,
    pub password: String,
    #[serde(default)]
    pub machine_id: Option<String>,
    #[serde(default)]
    pub totp_code: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegisterBody {
    pub username: String,
    pub password: String,
    pub activation_code: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RefreshBody {
    pub refresh_token: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogoutBody {
    #[serde(default)]
    pub refresh_token: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangePasswordBody {
    #[serde(default)]
    pub current_password: String,
    pub new_password: String,
    #[serde(default)]
    pub confirm_password: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoginResponseDto {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_in_secs: u64,
    pub user: UserSummaryDto,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserSummaryDto {
    pub username: String,
    pub role: String,
    pub unlimited: bool,
    pub remaining_bytes: u64,
    pub days_remaining: i32,
    pub expires_at: String,
    pub speed_limit_mbps: Option<u32>,
    pub bound_device_count: u32,
    pub max_device_count: u32,
    pub unbind_quota: u32,
    pub unbind_remaining: u32,
}

impl From<&User> for UserSummaryDto {
    fn from(u: &User) -> Self {
        Self {
            username: u.username.clone(),
            role: u.role.clone(),
            unlimited: u.unlimited,
            remaining_bytes: u.remaining_bytes,
            days_remaining: u.days_remaining,
            expires_at: u.expires_at.clone(),
            speed_limit_mbps: u.speed_limit_mbps,
            bound_device_count: u.bound_device_count,
            max_device_count: u.max_device_count,
            unbind_quota: u.unbind_quota,
            unbind_remaining: u.unbind_remaining,
        }
    }
}

impl LoginResponseDto {
    pub fn from_outcome(tokens: TokenPair, user: &User) -> Self {
        Self {
            access_token: tokens.access_token,
            refresh_token: tokens.refresh_token,
            expires_in_secs: tokens.expires_in_secs,
            user: UserSummaryDto::from(user),
        }
    }
}
