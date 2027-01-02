use serde::{Deserialize, Serialize};
pub use stannum_domain::{AuditLogEntry, GenerateLicensesSpec, License, RoleInfo, UserDeviceRecord};
pub use stannum_protocol::{DeletedDto, UserSummaryDto};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EditUserBody {
    #[serde(default)]
    pub new_password: Option<String>,
    #[serde(default)]
    pub days_remaining: Option<i32>,
    pub role: String,
    /// `None` = unchanged, `Some(-1)` = follow role default, `Some(0)` = Unlimited, `Some(n)` = MB/s.
    #[serde(default)]
    pub speed_limit_override_mbs: Option<i32>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResetUserBody {
    #[serde(default)]
    pub reset_traffic: bool,
    #[serde(default)]
    pub reset_duration: bool,
    #[serde(default)]
    pub reset_devices: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserDetailDto {
    pub user: UserSummaryDto,
    pub devices: Vec<UserDeviceRecord>,
    pub licenses: Vec<License>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RevokeUserLicenseResultDto {
    pub user: UserSummaryDto,
    pub license: License,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditQuery {
    #[serde(default = "default_limit")]
    pub limit: usize,
}

fn default_limit() -> usize {
    100
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BehaviorAuditQuery {
    #[serde(default)]
    pub username: Option<String>,
    #[serde(default = "default_behavior_range")]
    pub range: String,
    #[serde(default)]
    pub q: Option<String>,
    #[serde(default = "default_behavior_limit")]
    pub limit: usize,
}

fn default_behavior_range() -> String {
    "1h".to_string()
}

fn default_behavior_limit() -> usize {
    200
}
