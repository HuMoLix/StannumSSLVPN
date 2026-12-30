use serde::{Deserialize, Serialize};
pub use stannum_domain::{AuditLogEntry, GenerateLicensesSpec, License, RoleInfo};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EditUserBody {
    #[serde(default)]
    pub new_password: Option<String>,
    #[serde(default)]
    pub days_remaining: Option<i32>,
    pub role: String,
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

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeletedDto {
    pub deleted: String,
}
