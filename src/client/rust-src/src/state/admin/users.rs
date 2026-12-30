use crate::models::{
    is_admin_role, is_unlimited_role, is_valid_role, role_unbind_quota, AdminSnapshot,
    AdminUserStatus, EditUserRequest, MAX_ADMIN_COUNT, ROLE_ADMIN, ROLE_BANNED, ROLE_SUPER_ADMIN,
    ROLE_USER,
};
use crate::utils::format_expiry_after_days;

use super::super::seed::DEFAULT_REMAINING_BYTES;
use super::CoreState;

impl CoreState {
    fn validate_user_edit_permissions(
        &self,
        target_username: &str,
        target_role: &str,
        next_role: &str,
    ) -> Result<(), String> {
        let op_is_super = self.profile.role == ROLE_SUPER_ADMIN;
        if !op_is_super {
            if is_admin_role(target_role) {
                return Err("普通管理员无权操作管理员或超级管理员".to_string());
            }
            if is_admin_role(next_role) {
                return Err("仅超级管理员可分配管理员角色".to_string());
            }
        }
        if target_role == ROLE_SUPER_ADMIN && next_role != ROLE_SUPER_ADMIN {
            return Err("系统必须保留唯一的超级管理员，无法变更其角色".to_string());
        }
        if target_role != ROLE_SUPER_ADMIN && next_role == ROLE_SUPER_ADMIN {
            return Err("系统仅允许存在一个超级管理员".to_string());
        }
        if target_role != ROLE_ADMIN && next_role == ROLE_ADMIN {
            let current_admins = self
                .admin_users
                .iter()
                .filter(|u| u.role == ROLE_ADMIN)
                .count();
            if current_admins >= MAX_ADMIN_COUNT {
                return Err("系统最多仅允许存在 3 个管理员".to_string());
            }
        }
        if target_username == self.profile.username && next_role == ROLE_BANNED {
            return Err("不能封禁当前登录账号".to_string());
        }
        Ok(())
    }

    pub fn admin_edit_user(&mut self, req: EditUserRequest) -> Result<AdminSnapshot, String> {
        self.ensure_admin()?;
        if !is_valid_role(&req.role) {
            return Err("无效的用户角色".to_string());
        }
        let target_role = self
            .admin_users
            .iter()
            .find(|u| u.username == req.username)
            .map(|u| u.role.clone())
            .ok_or_else(|| "未找到该用户".to_string())?;
        self.validate_user_edit_permissions(&req.username, &target_role, &req.role)?;

        let mut changes = Vec::new();
        if let Some(pwd) = req.new_password.as_deref() {
            if !pwd.is_empty() {
                if pwd.chars().count() < 6 {
                    return Err("新密码长度至少为 6 位".to_string());
                }
                self.mock_users
                    .insert(req.username.clone(), pwd.to_string());
                changes.push("已重置密码".to_string());
            }
        }

        let next_unlimited = is_unlimited_role(&req.role);
        let next_unbind_quota = role_unbind_quota(&req.role);
        if target_role != req.role {
            changes.push(format!("角色→{}", req.role));
        }

        if let Some(user) = self
            .admin_users
            .iter_mut()
            .find(|u| u.username == req.username)
        {
            user.role = req.role.clone();
            user.unlimited = next_unlimited;
            user.unbind_quota = next_unbind_quota;
            if req.role == ROLE_BANNED {
                user.status = AdminUserStatus::Disabled;
                user.online = false;
                user.virtual_ip.clear();
            } else {
                user.status = AdminUserStatus::Active;
            }
            if next_unlimited {
                user.expires_at = "永久有效".to_string();
                user.days_remaining = 0;
                user.remaining_bytes = 0;
            } else {
                if let Some(days) = req.days_remaining {
                    let clamped = days.max(0);
                    if is_unlimited_role(&target_role) || clamped != user.days_remaining {
                        changes.push(format!("剩余时间→{clamped}天"));
                    }
                    user.days_remaining = clamped;
                    user.expires_at = format_expiry_after_days(clamped);
                } else if is_unlimited_role(&target_role) {
                    user.days_remaining = 30;
                    user.expires_at = format_expiry_after_days(30);
                    changes.push("剩余时间→30天".to_string());
                }
                if is_unlimited_role(&target_role)
                    && user.remaining_bytes == 0
                    && req.role != ROLE_BANNED
                {
                    user.remaining_bytes = DEFAULT_REMAINING_BYTES;
                }
            }
        }

        if req.username == self.profile.username {
            self.sync_active_session_from_user(&req.username, false);
        }

        let detail = if changes.is_empty() {
            "保存用户信息".to_string()
        } else {
            changes.join("，")
        };
        self.push_audit("编辑用户", &req.username, &detail);
        self.admin_snapshot()
    }

    pub fn admin_toggle_user_status(&mut self, username: &str) -> Result<AdminSnapshot, String> {
        self.ensure_admin()?;
        if username == self.profile.username {
            return Err("不能封禁当前登录账号".to_string());
        }
        let op_is_super = self.profile.role == ROLE_SUPER_ADMIN;
        let (target_role, target_status) = {
            let user = self
                .admin_users
                .iter()
                .find(|u| u.username == username)
                .ok_or_else(|| "未找到该用户".to_string())?;
            (user.role.clone(), user.status)
        };
        if target_role == ROLE_SUPER_ADMIN {
            return Err("不能封禁超级管理员账号".to_string());
        }
        if !op_is_super && is_admin_role(&target_role) {
            return Err("普通管理员无权操作管理员账号".to_string());
        }

        let unban = target_role == ROLE_BANNED || target_status == AdminUserStatus::Disabled;
        if let Some(user) = self.admin_users.iter_mut().find(|u| u.username == username) {
            if unban {
                user.role = ROLE_USER.to_string();
                user.status = AdminUserStatus::Active;
                user.unlimited = false;
                user.unbind_quota = 1;
            } else {
                user.role = ROLE_BANNED.to_string();
                user.status = AdminUserStatus::Disabled;
                user.unlimited = false;
                user.unbind_quota = 1;
                user.online = false;
                user.virtual_ip.clear();
            }
        }
        let label = if unban { "解除封禁" } else { "封禁账号" };
        let detail = if unban {
            "已恢复为普通用户"
        } else {
            "已封禁并禁止登录"
        };
        self.push_audit(label, username, detail);
        self.admin_snapshot()
    }

    pub fn admin_kick_user(&mut self, username: &str) -> Result<AdminSnapshot, String> {
        self.ensure_admin()?;
        let op_is_super = self.profile.role == ROLE_SUPER_ADMIN;
        let target_role = self
            .admin_users
            .iter()
            .find(|u| u.username == username)
            .map(|u| u.role.clone())
            .ok_or_else(|| "未找到该用户".to_string())?;
        if !op_is_super && is_admin_role(&target_role) && username != self.profile.username {
            return Err("普通管理员无权下线管理员或超级管理员".to_string());
        }
        if username == self.profile.username {
            let _ = self.disconnect();
        } else {
            self.set_admin_user_online(username, false, "");
        }
        self.push_audit("强制下线", username, "已断开目标会话");
        self.admin_snapshot()
    }
}
