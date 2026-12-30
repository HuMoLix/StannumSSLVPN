use std::sync::Arc;

use serde::Serialize;
use stannum_domain::{mask_license_key, DomainError, DomainResult};

use crate::ports::{LicenseRepo, UserRepo};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileLicenseRecord {
    pub index: u32,
    pub license_key: String,
    pub activated_at: String,
    pub duration: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserProfileView {
    pub username: String,
    pub role: String,
    pub unlimited_access: bool,
    pub remaining_bytes: u64,
    pub activated_at: String,
    pub license_key_masked: String,
    pub expires_at: String,
    pub days_remaining: i32,
    pub bound_device_count: u32,
    pub max_device_count: u32,
    pub unbind_quota: u32,
    pub unbind_remaining: u32,
    pub license_history: Vec<ProfileLicenseRecord>,
}

pub struct ProfileService {
    users: Arc<dyn UserRepo>,
    licenses: Arc<dyn LicenseRepo>,
}

impl ProfileService {
    pub fn new(users: Arc<dyn UserRepo>, licenses: Arc<dyn LicenseRepo>) -> Self {
        Self { users, licenses }
    }

    pub async fn get_profile(&self, username: &str) -> DomainResult<UserProfileView> {
        let user = self
            .users
            .find_by_username(username)
            .await?
            .ok_or_else(|| DomainError::NotFound("未找到该用户".to_string()))?;

        let (activated_at, license_key_masked, license_history) = if user.unlimited {
            ("免激活".to_string(), String::new(), Vec::new())
        } else {
            let lics = self.licenses.list_by_user(username).await?;
            let history: Vec<ProfileLicenseRecord> = lics
                .into_iter()
                .enumerate()
                .map(|(i, l)| ProfileLicenseRecord {
                    index: (i + 1) as u32,
                    license_key: l.code,
                    activated_at: l.created_at,
                    duration: format!("{} 天", l.duration_days),
                })
                .collect();
            if let Some(first) = history.first() {
                (
                    first.activated_at.clone(),
                    mask_license_key(&first.license_key),
                    history,
                )
            } else {
                ("—".to_string(), String::new(), Vec::new())
            }
        };

        Ok(UserProfileView {
            username: user.username,
            role: user.role,
            unlimited_access: user.unlimited,
            remaining_bytes: user.remaining_bytes,
            activated_at,
            license_key_masked,
            expires_at: user.expires_at,
            days_remaining: user.days_remaining,
            bound_device_count: user.bound_device_count,
            max_device_count: user.max_device_count,
            unbind_quota: user.unbind_quota,
            unbind_remaining: user.unbind_remaining,
            license_history,
        })
    }
}
