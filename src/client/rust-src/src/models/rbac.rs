pub const ROLE_SUPER_ADMIN: &str = "超级管理员";
pub const ROLE_ADMIN: &str = "管理员";
pub const ROLE_VIP: &str = "VIP";
pub const ROLE_USER: &str = "普通用户";
pub const ROLE_BANNED: &str = "封禁";
pub const MAX_ADMIN_COUNT: usize = 3;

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
