use std::sync::Arc;

use stannum_domain::{
    format_expiry_after_days, is_admin_role, is_unlimited_role, role_unbind_quota,
    validate_user_role_edit, DomainError, DomainResult, RoleInfo, User, UserStatus,
    DEFAULT_NEW_USER_QUOTA_BYTES, ROLE_ADMIN, ROLE_BANNED, ROLE_SUPER_ADMIN, ROLE_USER,
};

use crate::audit_service::AuditService;
use crate::ports::{PasswordHasher, RoleRepo, TunnelControlPort, UserRepo};

pub struct EditUserCommand {
    pub username: String,
    pub new_password: Option<String>,
    pub days_remaining: Option<i32>,
    pub role: String,
}

pub struct RbacService {
    users: Arc<dyn UserRepo>,
    roles: Arc<dyn RoleRepo>,
    hasher: Arc<dyn PasswordHasher>,
    tunnel: Arc<dyn TunnelControlPort>,
    audit: Arc<AuditService>,
}

impl RbacService {
    pub fn new(
        users: Arc<dyn UserRepo>,
        roles: Arc<dyn RoleRepo>,
        hasher: Arc<dyn PasswordHasher>,
        tunnel: Arc<dyn TunnelControlPort>,
        audit: Arc<AuditService>,
    ) -> Self {
        Self {
            users,
            roles,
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

        let next_unlimited = is_unlimited_role(&cmd.role);
        let next_unbind = role_unbind_quota(&cmd.role);
        target.role = cmd.role.clone();
        target.unlimited = next_unlimited;
        target.unbind_quota = next_unbind;
        target.unbind_remaining = target.unbind_remaining.min(next_unbind);

        if cmd.role == ROLE_BANNED {
            target.status = UserStatus::Disabled;
            let _ = self.tunnel.kick_user(&target.username, "账号已被封禁").await;
        } else {
            target.status = UserStatus::Active;
        }

        if next_unlimited {
            target.expires_at = "永久有效".to_string();
            target.days_remaining = 0;
            target.remaining_bytes = 0;
        } else {
            if let Some(days) = cmd.days_remaining {
                let clamped = days.max(0);
                if is_unlimited_role(&prev_role) || clamped != target.days_remaining {
                    changes.push(format!("剩余时间→{clamped}天"));
                }
                target.days_remaining = clamped;
                target.expires_at = format_expiry_after_days(clamped);
            } else if is_unlimited_role(&prev_role) {
                target.days_remaining = 30;
                target.expires_at = format_expiry_after_days(30);
                changes.push("剩余时间→30天".to_string());
            }
            if is_unlimited_role(&prev_role)
                && target.remaining_bytes == 0
                && cmd.role != ROLE_BANNED
            {
                target.remaining_bytes = DEFAULT_NEW_USER_QUOTA_BYTES;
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
            target.unlimited = false;
            target.unbind_quota = 1;
        } else {
            target.role = ROLE_BANNED.to_string();
            target.status = UserStatus::Disabled;
            target.unlimited = false;
            target.unbind_quota = 1;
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
