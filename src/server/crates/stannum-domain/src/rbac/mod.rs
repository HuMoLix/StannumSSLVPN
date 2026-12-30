use serde::{Deserialize, Serialize};

use crate::error::{DomainError, DomainResult};

pub const ROLE_SUPER_ADMIN: &str = "超级管理员";
pub const ROLE_ADMIN: &str = "管理员";
pub const ROLE_VIP: &str = "VIP";
pub const ROLE_USER: &str = "普通用户";
pub const ROLE_BANNED: &str = "封禁";
pub const MAX_ADMIN_COUNT: usize = 3;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RoleInfo {
    pub name: String,
    pub description: String,
    pub unlimited: bool,
    pub unbind_quota: u32,
    pub is_admin: bool,
}

pub fn is_admin_role(role: &str) -> bool {
    matches!(role, ROLE_ADMIN | ROLE_SUPER_ADMIN)
}

pub fn is_unlimited_role(role: &str) -> bool {
    is_admin_role(role)
}

pub fn is_valid_role(role: &str) -> bool {
    matches!(
        role,
        ROLE_SUPER_ADMIN | ROLE_ADMIN | ROLE_VIP | ROLE_USER | ROLE_BANNED
    )
}

pub fn role_unbind_quota(role: &str) -> u32 {
    match role {
        ROLE_VIP | ROLE_ADMIN | ROLE_SUPER_ADMIN => 10,
        _ => 1,
    }
}

pub fn default_roles() -> Vec<RoleInfo> {
    vec![
        RoleInfo {
            name: ROLE_SUPER_ADMIN.to_string(),
            description: "唯一超级管理员，拥有全部权限且不可被降级或封禁".to_string(),
            unlimited: true,
            unbind_quota: 10,
            is_admin: true,
        },
        RoleInfo {
            name: ROLE_ADMIN.to_string(),
            description: "最多 3 位，可管理普通用户/VIP 及激活码，不可操作管理员".to_string(),
            unlimited: true,
            unbind_quota: 10,
            is_admin: true,
        },
        RoleInfo {
            name: ROLE_VIP.to_string(),
            description: "高级用户，每月可解绑 10 次设备".to_string(),
            unlimited: false,
            unbind_quota: 10,
            is_admin: false,
        },
        RoleInfo {
            name: ROLE_USER.to_string(),
            description: "普通用户，每月可解绑 1 次设备".to_string(),
            unlimited: false,
            unbind_quota: 1,
            is_admin: false,
        },
        RoleInfo {
            name: ROLE_BANNED.to_string(),
            description: "已封禁，禁止登录与建立隧道".to_string(),
            unlimited: false,
            unbind_quota: 1,
            is_admin: false,
        },
    ]
}

pub fn validate_user_role_edit(
    operator_username: &str,
    operator_role: &str,
    target_username: &str,
    target_role: &str,
    next_role: &str,
    current_admin_count: usize,
) -> DomainResult<()> {
    if !is_valid_role(next_role) {
        return Err(DomainError::Validation("无效的用户角色".to_string()));
    }
    let op_is_super = operator_role == ROLE_SUPER_ADMIN;
    if !op_is_super {
        if is_admin_role(target_role) {
            return Err(DomainError::Forbidden(
                "普通管理员无权操作管理员或超级管理员".to_string(),
            ));
        }
        if is_admin_role(next_role) {
            return Err(DomainError::Forbidden(
                "仅超级管理员可分配管理员角色".to_string(),
            ));
        }
    }
    if target_role == ROLE_SUPER_ADMIN && next_role != ROLE_SUPER_ADMIN {
        return Err(DomainError::Validation(
            "系统必须保留唯一的超级管理员，无法变更其角色".to_string(),
        ));
    }
    if target_role != ROLE_SUPER_ADMIN && next_role == ROLE_SUPER_ADMIN {
        return Err(DomainError::Validation(
            "系统仅允许存在一个超级管理员".to_string(),
        ));
    }
    if target_role != ROLE_ADMIN && next_role == ROLE_ADMIN && current_admin_count >= MAX_ADMIN_COUNT
    {
        return Err(DomainError::Validation(
            "系统最多仅允许存在 3 个管理员".to_string(),
        ));
    }
    if target_username == operator_username && next_role == ROLE_BANNED {
        return Err(DomainError::Validation("不能封禁当前登录账号".to_string()));
    }
    Ok(())
}
