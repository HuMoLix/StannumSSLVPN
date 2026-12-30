use std::collections::{HashMap, VecDeque};

use crate::models::{
    AdminAuditEntry, AdminLicenseItem, AdminLicenseStatus, AdminUserItem, AdminUserStatus,
    GatewayOption, ROLE_ADMIN, ROLE_BANNED, ROLE_SUPER_ADMIN, ROLE_USER, ROLE_VIP,
};

pub const MOCK_SERVER_ADDRESS: &str = "vpn.example.com:443";
pub const MOCK_DEFAULT_ACCOUNT: &str = "HuMoLix";
pub const MOCK_DEFAULT_PASSWORD: &str = "123456";
pub const MOCK_ACTIVATION_CODE_PREFIX: &str = "KEY-";

pub(in crate::state) const MAX_SERVER_HISTORY: usize = 8;
pub(in crate::state) const MAX_HISTORY_POINTS: usize = 20;
pub(in crate::state) const MAX_LOGS: usize = 200;
pub(in crate::state) const MAX_ADMIN_AUDIT_LOGS: usize = 100;
pub(in crate::state) const DEFAULT_REMAINING_BYTES: u64 = 50 * 1024 * 1024 * 1024;
pub(in crate::state) const GIB: u64 = 1024 * 1024 * 1024;
pub(in crate::state) const INITIAL_RNG_SEED: u64 = 0x5EED_CAFE_1234_5678;
pub(in crate::state) const INITIAL_AUDIT_SEQ: u64 = 3;

pub(in crate::state) fn default_gateways() -> Vec<GatewayOption> {
    vec![GatewayOption {
        host: MOCK_SERVER_ADDRESS.to_string(),
        label: "默认网关".to_string(),
        rtt_ms: 18,
    }]
}

pub(in crate::state) fn seed_mock_users() -> HashMap<String, String> {
    let mut mock_users = HashMap::new();
    for account in [MOCK_DEFAULT_ACCOUNT, "admin", "vip", "demo", "zhangsan"] {
        mock_users.insert(account.to_string(), MOCK_DEFAULT_PASSWORD.to_string());
    }
    mock_users
}

pub(in crate::state) fn seed_admin_licenses() -> Vec<AdminLicenseItem> {
    vec![
        AdminLicenseItem {
            code: "KEY-7A2E-91BC-4F0D".to_string(),
            duration_days: 30,
            quota_gb: 50,
            speed_limit_enabled: true,
            speed_limit_mbps: Some(50),
            status: AdminLicenseStatus::Unused,
            used_by: None,
            created_at: "2026-12-28 18:20".to_string(),
        },
        AdminLicenseItem {
            code: "KEY-3D8F-52KA-8Q1M".to_string(),
            duration_days: 90,
            quota_gb: 200,
            speed_limit_enabled: false,
            speed_limit_mbps: None,
            status: AdminLicenseStatus::Unused,
            used_by: None,
            created_at: "2026-12-28 18:20".to_string(),
        },
        AdminLicenseItem {
            code: "KEY-8F3A-92C1-OKXU".to_string(),
            duration_days: 120,
            quota_gb: 200,
            speed_limit_enabled: false,
            speed_limit_mbps: None,
            status: AdminLicenseStatus::Used,
            used_by: Some("vip".to_string()),
            created_at: "2026-01-01 20:23".to_string(),
        },
        AdminLicenseItem {
            code: "KEY-5P4W-61NZ-2R7C".to_string(),
            duration_days: 30,
            quota_gb: 50,
            speed_limit_enabled: true,
            speed_limit_mbps: Some(100),
            status: AdminLicenseStatus::Used,
            used_by: Some("demo".to_string()),
            created_at: "2026-12-10 10:15".to_string(),
        },
        AdminLicenseItem {
            code: "KEY-0X9Q-11VE-7T2B".to_string(),
            duration_days: 30,
            quota_gb: 50,
            speed_limit_enabled: false,
            speed_limit_mbps: None,
            status: AdminLicenseStatus::Revoked,
            used_by: None,
            created_at: "2026-11-22 14:40".to_string(),
        },
    ]
}

pub(in crate::state) fn seed_admin_users() -> Vec<AdminUserItem> {
    vec![
        AdminUserItem {
            username: "HuMoLix".to_string(),
            role: ROLE_SUPER_ADMIN.to_string(),
            status: AdminUserStatus::Active,
            online: false,
            virtual_ip: String::new(),
            expires_at: "永久有效".to_string(),
            days_remaining: 0,
            remaining_bytes: 0,
            unlimited: true,
            unbind_quota: 10,
            bound_device_count: 1,
            max_device_count: 5,
        },
        AdminUserItem {
            username: "admin".to_string(),
            role: ROLE_ADMIN.to_string(),
            status: AdminUserStatus::Active,
            online: true,
            virtual_ip: "10.10.10.2".to_string(),
            expires_at: "永久有效".to_string(),
            days_remaining: 0,
            remaining_bytes: 0,
            unlimited: true,
            unbind_quota: 10,
            bound_device_count: 1,
            max_device_count: 3,
        },
        AdminUserItem {
            username: "vip".to_string(),
            role: ROLE_VIP.to_string(),
            status: AdminUserStatus::Active,
            online: true,
            virtual_ip: "10.10.10.6".to_string(),
            expires_at: "2027-04-28 23:59".to_string(),
            days_remaining: 120,
            remaining_bytes: 200 * GIB,
            unlimited: false,
            unbind_quota: 10,
            bound_device_count: 1,
            max_device_count: 2,
        },
        AdminUserItem {
            username: "demo".to_string(),
            role: ROLE_USER.to_string(),
            status: AdminUserStatus::Active,
            online: true,
            virtual_ip: "10.10.10.8".to_string(),
            expires_at: "2027-01-03 18:00".to_string(),
            days_remaining: 5,
            remaining_bytes: 14 * GIB,
            unlimited: false,
            unbind_quota: 1,
            bound_device_count: 1,
            max_device_count: 1,
        },
        AdminUserItem {
            username: "zhangsan".to_string(),
            role: ROLE_BANNED.to_string(),
            status: AdminUserStatus::Disabled,
            online: false,
            virtual_ip: String::new(),
            expires_at: "2026-12-20 12:00".to_string(),
            days_remaining: 0,
            remaining_bytes: 0,
            unlimited: false,
            unbind_quota: 1,
            bound_device_count: 0,
            max_device_count: 1,
        },
    ]
}

pub(in crate::state) fn seed_admin_audit_logs() -> VecDeque<AdminAuditEntry> {
    VecDeque::from(vec![
        AdminAuditEntry {
            id: "audit-1".to_string(),
            time: "2026-12-29 01:15".to_string(),
            operator: "HuMoLix".to_string(),
            action: "生成激活码".to_string(),
            target: "2 个激活码".to_string(),
            detail: "30/90 天配额批量生成".to_string(),
        },
        AdminAuditEntry {
            id: "audit-2".to_string(),
            time: "2026-12-28 16:40".to_string(),
            operator: "admin".to_string(),
            action: "封禁账号".to_string(),
            target: "zhangsan".to_string(),
            detail: "授权已到期，已封禁登录权限".to_string(),
        },
        AdminAuditEntry {
            id: "audit-3".to_string(),
            time: "2026-12-26 09:30".to_string(),
            operator: "HuMoLix".to_string(),
            action: "编辑用户".to_string(),
            target: "admin".to_string(),
            detail: "角色设为管理员".to_string(),
        },
    ])
}
