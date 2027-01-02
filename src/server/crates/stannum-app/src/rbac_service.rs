use std::collections::HashSet;
use std::sync::Arc;

use serde::Serialize;
use stannum_domain::{
    format_expiry_after_days, is_admin_role, is_infinite_duration, is_infinite_traffic,
    role_max_devices_dto, role_unbind_quota, validate_user_role_edit, DomainError, DomainResult,
    License, RoleInfo, User, UserDeviceRecord, UserStatus, ROLE_ADMIN, ROLE_BANNED,
    ROLE_SUPER_ADMIN, ROLE_USER, SUPER_ADMIN_TRAFFIC_BYTES, UNLIMITED_DURATION_DAYS,
};

use crate::audit_service::AuditService;
use crate::ports::{DeviceRepo, LicenseRepo, PasswordHasher, RoleRepo, TunnelControlPort, UserRepo};

pub struct EditUserCommand {
    pub username: String,
    pub new_password: Option<String>,
    pub days_remaining: Option<i32>,
    pub role: String,
    /// `None` = unchanged, `Some(-1)` = follow role default, `Some(0)` = manual Unlimited,
    /// `Some(v)` = manual cap in MB/s.
    pub speed_limit_override_mbs: Option<i32>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserDetailView {
    pub user: User,
    pub devices: Vec<UserDeviceRecord>,
    pub licenses: Vec<License>,
}

pub struct RbacService {
    users: Arc<dyn UserRepo>,
    roles: Arc<dyn RoleRepo>,
    licenses: Arc<dyn LicenseRepo>,
    devices: Arc<dyn DeviceRepo>,
    hasher: Arc<dyn PasswordHasher>,
    tunnel: Arc<dyn TunnelControlPort>,
    audit: Arc<AuditService>,
}

impl RbacService {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        users: Arc<dyn UserRepo>,
        roles: Arc<dyn RoleRepo>,
        licenses: Arc<dyn LicenseRepo>,
        devices: Arc<dyn DeviceRepo>,
        hasher: Arc<dyn PasswordHasher>,
        tunnel: Arc<dyn TunnelControlPort>,
        audit: Arc<AuditService>,
    ) -> Self {
        Self {
            users,
            roles,
            licenses,
            devices,
            hasher,
            tunnel,
            audit,
        }
    }

    pub async fn list_roles(&self) -> DomainResult<Vec<RoleInfo>> {
        self.roles.list_all().await
    }

    pub async fn list_users(&self) -> DomainResult<Vec<User>> {
        self.users.list_all().await
    }

    pub async fn get_user_detail(&self, username: &str) -> DomainResult<UserDetailView> {
        let user = self
            .users
            .find_by_username(username)
            .await?
            .ok_or_else(|| DomainError::NotFound("未找到该用户".to_string()))?;
        let active: HashSet<(String, String)> = self
            .tunnel
            .active_user_devices()
            .await
            .into_iter()
            .collect();
        let mut devices = user.devices.clone();
        for d in &mut devices {
            d.is_actived = active.contains(&(user.username.clone(), d.device_hash.clone()));
        }
        let licenses = self.licenses.list_by_user(username).await?;
        Ok(UserDetailView {
            user,
            devices,
            licenses,
        })
    }

    pub async fn edit_user(
        &self,
        operator_username: &str,
        operator_role: &str,
        cmd: EditUserCommand,
    ) -> DomainResult<User> {
        let mut target = self
            .users
            .find_by_username(&cmd.username)
            .await?
            .ok_or_else(|| DomainError::NotFound("未找到该用户".to_string()))?;

        let admin_count = self.users.count_by_role(ROLE_ADMIN).await?;
        validate_user_role_edit(
            operator_username,
            operator_role,
            &target.username,
            &target.role,
            &cmd.role,
            admin_count,
        )?;

        let mut changes = Vec::new();
        if let Some(pwd) = cmd.new_password.as_deref() {
            if !pwd.is_empty() {
                if pwd.chars().count() < 6 {
                    return Err(DomainError::Validation("新密码长度至少为 6 位".to_string()));
                }
                target.pw_key = self.hasher.derive_key(&target.username, pwd);
                changes.push("已重置密码".to_string());
            }
        }

        let prev_role = target.role.clone();
        if prev_role != cmd.role {
            changes.push(format!("角色→{}", cmd.role));
        }

        let next_unbind = role_unbind_quota(&cmd.role);
        target.role = cmd.role.clone();
        target.max_device_count = role_max_devices_dto(&cmd.role);
        target.unbind_quota = next_unbind;
        target.unbind_remaining = target.unbind_remaining.min(next_unbind);

        if cmd.role == ROLE_BANNED {
            target.status = UserStatus::Disabled;
            let _ = self.tunnel.kick_user(&target.username, "账号已被封禁").await;
        } else {
            target.status = UserStatus::Active;
        }

        if cmd.role == ROLE_SUPER_ADMIN {
            if !is_infinite_duration(target.days_remaining) {
                target.days_remaining = UNLIMITED_DURATION_DAYS;
            }
            if !is_infinite_traffic(target.remaining_bytes) {
                target.remaining_bytes = SUPER_ADMIN_TRAFFIC_BYTES;
            }
            target.expires_at = "永久有效".to_string();
            target.unlimited = true;
        } else if let Some(days) = cmd.days_remaining {
            if days != target.days_remaining {
                changes.push(format!("剩余时间→{days}天"));
            }
            target.days_remaining = days;
            target.expires_at = format_expiry_after_days(days);
            target.unlimited = is_infinite_traffic(target.remaining_bytes);
        }

        if let Some(ov) = cmd.speed_limit_override_mbs {
            if ov < 0 {
                if target.speed_limit_override_mbs.is_some() {
                    changes.push("速率→跟随角色默认".to_string());
                }
                target.speed_limit_override_mbs = None;
            } else if ov == 0 {
                if target.speed_limit_override_mbs != Some(0) {
                    changes.push("速率→不限速".to_string());
                }
                target.speed_limit_override_mbs = Some(0);
            } else {
                let capped = ov as u32;
                if target.speed_limit_override_mbs != Some(capped) {
                    changes.push(format!("速率→{capped} MB/s"));
                }
                target.speed_limit_override_mbs = Some(capped);
            }
        }

        self.users.update(target.clone()).await?;
        let detail = if changes.is_empty() {
            "保存用户信息".to_string()
        } else {
            changes.join("，")
        };
        let _ = self
            .audit
            .record(operator_username, "编辑用户", &cmd.username, &detail)
            .await;
        Ok(target)
    }

    pub async fn reset_user(
        &self,
        operator_username: &str,
        operator_role: &str,
        target_username: &str,
        reset_traffic: bool,
        reset_duration: bool,
        reset_devices: bool,
    ) -> DomainResult<User> {
        let mut target = self
            .users
            .find_by_username(target_username)
            .await?
            .ok_or_else(|| DomainError::NotFound("未找到该用户".to_string()))?;

        if operator_role != ROLE_SUPER_ADMIN && is_admin_role(&target.role) {
            return Err(DomainError::Forbidden(
                "普通管理员无权操作管理员账号".to_string(),
            ));
        }

        let mut actions = Vec::new();
        if reset_traffic {
            if target.role == ROLE_SUPER_ADMIN {
                target.remaining_bytes = SUPER_ADMIN_TRAFFIC_BYTES;
                target.unlimited = true;
            } else {
                target.remaining_bytes = 0;
                target.unlimited = false;
            }
            actions.push("重置流量");
        }
        if reset_duration {
            if target.role == ROLE_SUPER_ADMIN {
                target.days_remaining = UNLIMITED_DURATION_DAYS;
                target.expires_at = "永久有效".to_string();
            } else {
                target.days_remaining = 0;
                target.expires_at = "已到期".to_string();
            }
            actions.push("重置时间");
        }
        if reset_devices {
            target.devices.clear();
            target.bound_device_count = 0;
            let _ = self.devices.unbind_user_devices(target_username).await;
            let _ = self.tunnel.kick_user(target_username, "管理员重置设备绑定").await;
            actions.push("重置设备");
        }

        self.users.update(target.clone()).await?;
        let detail = if actions.is_empty() {
            "无变更".to_string()
        } else {
            actions.join(" / ")
        };
        let _ = self
            .audit
            .record(operator_username, "重置用户", target_username, &detail)
            .await;
        Ok(target)
    }

    pub async fn toggle_device_ban(
        &self,
        operator_username: &str,
        operator_role: &str,
        target_username: &str,
        device_hash: &str,
    ) -> DomainResult<User> {
        let mut target = self
            .users
            .find_by_username(target_username)
            .await?
            .ok_or_else(|| DomainError::NotFound("未找到该用户".to_string()))?;

        if operator_role != ROLE_SUPER_ADMIN && is_admin_role(&target.role) {
            return Err(DomainError::Forbidden(
                "普通管理员无权操作管理员设备".to_string(),
            ));
        }

        let dev = target
            .devices
            .iter_mut()
            .find(|d| d.device_hash == device_hash)
            .ok_or_else(|| DomainError::NotFound("未找到该设备记录".to_string()))?;
        dev.is_banned = !dev.is_banned;
        let banned_now = dev.is_banned;
        if banned_now {
            dev.is_actived = false;
        }
        self.users.update(target.clone()).await?;
        if banned_now {
            let _ = self.tunnel.kick_user(target_username, "设备已被管理员封禁").await;
        }
        let _ = self
            .audit
            .record(
                operator_username,
                if banned_now { "封禁设备" } else { "解封设备" },
                target_username,
                device_hash,
            )
            .await;
        Ok(target)
    }

    pub async fn remove_user_device(
        &self,
        operator_username: &str,
        operator_role: &str,
        target_username: &str,
        device_hash: &str,
    ) -> DomainResult<User> {
        let mut target = self
            .users
            .find_by_username(target_username)
            .await?
            .ok_or_else(|| DomainError::NotFound("未找到该用户".to_string()))?;

        if operator_role != ROLE_SUPER_ADMIN && is_admin_role(&target.role) {
            return Err(DomainError::Forbidden(
                "普通管理员无权操作管理员设备".to_string(),
            ));
        }

        let before = target.devices.len();
        target.devices.retain(|d| d.device_hash != device_hash);
        if target.devices.len() == before {
            return Err(DomainError::NotFound("未找到该设备记录".to_string()));
        }
        target.bound_device_count = target.devices.len() as u32;
        self.users.update(target.clone()).await?;
        let _ = self.tunnel.kick_user(target_username, "设备已被管理员移除").await;
        let _ = self
            .audit
            .record(operator_username, "移除设备", target_username, device_hash)
            .await;
        Ok(target)
    }

    pub async fn toggle_user_status(
        &self,
        operator_username: &str,
        operator_role: &str,
        target_username: &str,
    ) -> DomainResult<User> {
        if target_username == operator_username {
            return Err(DomainError::Validation("不能封禁当前登录账号".to_string()));
        }
        let mut target = self
            .users
            .find_by_username(target_username)
            .await?
            .ok_or_else(|| DomainError::NotFound("未找到该用户".to_string()))?;

        if target.role == ROLE_SUPER_ADMIN {
            return Err(DomainError::Forbidden("不能封禁超级管理员账号".to_string()));
        }
        if operator_role != ROLE_SUPER_ADMIN && is_admin_role(&target.role) {
            return Err(DomainError::Forbidden(
                "普通管理员无权操作管理员账号".to_string(),
            ));
        }

        let unban = target.role == ROLE_BANNED || target.status == UserStatus::Disabled;
        if unban {
            target.role = ROLE_USER.to_string();
            target.status = UserStatus::Active;
            target.max_device_count = role_max_devices_dto(ROLE_USER);
            target.unbind_quota = role_unbind_quota(ROLE_USER);
        } else {
            target.role = ROLE_BANNED.to_string();
            target.status = UserStatus::Disabled;
            target.max_device_count = role_max_devices_dto(ROLE_BANNED);
            target.unbind_quota = role_unbind_quota(ROLE_BANNED);
            let _ = self.tunnel.kick_user(target_username, "账号已被封禁").await;
        }

        self.users.update(target.clone()).await?;
        let (action, detail) = if unban {
            ("解除封禁", "已恢复为普通用户")
        } else {
            ("封禁账号", "已封禁并禁止登录")
        };
        let _ = self
            .audit
            .record(operator_username, action, target_username, detail)
            .await;
        Ok(target)
    }
}
