use std::sync::Arc;

use stannum_domain::{DeviceBinding, DomainError, DomainResult};

use crate::audit_service::AuditService;
use crate::ports::{DeviceRepo, TunnelControlPort, UserRepo};

pub struct DeviceService {
    users: Arc<dyn UserRepo>,
    devices: Arc<dyn DeviceRepo>,
    tunnel: Arc<dyn TunnelControlPort>,
    audit: Arc<AuditService>,
}

impl DeviceService {
    pub fn new(
        users: Arc<dyn UserRepo>,
        devices: Arc<dyn DeviceRepo>,
        tunnel: Arc<dyn TunnelControlPort>,
        audit: Arc<AuditService>,
    ) -> Self {
        Self {
            users,
            devices,
            tunnel,
            audit,
        }
    }

    pub async fn list_user_devices(&self, username: &str) -> DomainResult<Vec<DeviceBinding>> {
        self.devices.list_by_user(username).await
    }

    pub async fn list_all_devices(&self) -> DomainResult<Vec<DeviceBinding>> {
        self.devices.list_all().await
    }

    pub async fn unbind_user_device(&self, username: &str) -> DomainResult<(u32, u32)> {
        let mut user = self
            .users
            .find_by_username(username)
            .await?
            .ok_or_else(|| DomainError::NotFound("未找到该用户".to_string()))?;

        if user.unbind_remaining == 0 {
            return Err(DomainError::QuotaExceeded(format!(
                "本月解绑次数已用完（限每月 {} 次）",
                user.unbind_quota
            )));
        }

        user.unbind_remaining -= 1;
        user.devices.clear();
        user.bound_device_count = 0;
        let remaining = user.unbind_remaining;
        let quota = user.unbind_quota;
        self.users.update(user).await?;
        self.devices.unbind_user_devices(username).await?;
        let _ = self.tunnel.kick_user(username, "设备已解绑").await;
        let _ = self
            .audit
            .record(username, "解绑设备", username, &format!("剩余次数 {remaining}/{quota}"))
            .await;
        Ok((remaining, quota))
    }

    pub async fn admin_unbind_user(&self, operator: &str, username: &str) -> DomainResult<usize> {
        let mut user = self
            .users
            .find_by_username(username)
            .await?
            .ok_or_else(|| DomainError::NotFound("未找到该用户".to_string()))?;
        user.devices.clear();
        user.bound_device_count = 0;
        self.users.update(user).await?;
        let count = self.devices.unbind_user_devices(username).await?;
        let _ = self.tunnel.kick_user(username, "管理员重置设备绑定").await;
        let _ = self
            .audit
            .record(operator, "重置设备", username, &format!("已解绑 {count} 台设备"))
            .await;
        Ok(count)
    }
}
