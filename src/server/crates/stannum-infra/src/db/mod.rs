pub mod repos;

use std::collections::{HashMap, VecDeque};
use std::fs;
use std::path::PathBuf;
use std::sync::RwLock;

use serde::{Deserialize, Serialize};
use stannum_domain::{
    default_roles, format_datetime_now, now_unix_secs, AuditLogEntry, DeviceBinding, GatewayNode,
    GatewayStatus, License, LicenseStatus, RoleInfo, SessionRecord, User, UserStatus,
};
use stannum_protocol::derive_password_key;

use crate::config::ServerConfig;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DbData {
    pub users: HashMap<String, User>,
    pub roles: Vec<RoleInfo>,
    pub licenses: Vec<License>,
    pub devices: Vec<DeviceBinding>,
    pub gateways: Vec<GatewayNode>,
    pub sessions: Vec<SessionRecord>,
    pub audit_logs: VecDeque<AuditLogEntry>,
    pub audit_seq: u64,
}

pub struct Database {
    pub inner: RwLock<DbData>,
    file_path: Option<PathBuf>,
}

impl Database {
    pub fn new(config: &ServerConfig) -> Self {
        let file_path = config.data_file.clone();
        let data = file_path
            .as_ref()
            .and_then(|p| fs::read_to_string(p).ok())
            .and_then(|raw| serde_json::from_str::<DbData>(&raw).ok())
            .unwrap_or_else(|| seed_db(config));
        Self {
            inner: RwLock::new(data),
            file_path,
        }
    }

    pub fn persist(&self) {
        let Some(path) = self.file_path.as_ref() else {
            return;
        };
        let Ok(guard) = self.inner.read() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(&*guard) {
            let _ = fs::write(path, json);
        }
    }
}

fn seed_db(config: &ServerConfig) -> DbData {
    let now = format_datetime_now();
    let mut users = HashMap::new();
    for u in &config.users {
        users.insert(
            u.username.clone(),
            User {
                username: u.username.clone(),
                pw_key: derive_password_key(&u.username, &u.password),
                role: u.role.clone(),
                status: if u.banned {
                    UserStatus::Disabled
                } else {
                    UserStatus::Active
                },
                unlimited: u.unlimited,
                remaining_bytes: u.quota_bytes,
                days_remaining: u.days_remaining,
                expires_at: u.expires_at.clone(),
                speed_limit_mbps: u.speed_limit_mbps,
                max_device_count: u.max_device_count,
                bound_device_count: if u.banned { 0 } else { 1 },
                unbind_quota: u.unbind_quota,
                unbind_remaining: u.unbind_quota,
                totp_secret: None,
                created_at: now.clone(),
            },
        );
    }

    let licenses = vec![
        License {
            code: "KEY-7A2E-91BC-4F0D".to_string(),
            duration_days: 30,
            quota_gb: 50,
            speed_limit_enabled: true,
            speed_limit_mbps: Some(50),
            status: LicenseStatus::Unused,
            used_by: None,
            created_at: "2026-12-28 18:20".to_string(),
        },
        License {
            code: "KEY-3D8F-52KA-8Q1M".to_string(),
            duration_days: 90,
            quota_gb: 200,
            speed_limit_enabled: false,
            speed_limit_mbps: None,
            status: LicenseStatus::Unused,
            used_by: None,
            created_at: "2026-12-28 18:20".to_string(),
        },
        License {
            code: "KEY-8F3A-92C1-OKXU".to_string(),
            duration_days: 120,
            quota_gb: 200,
            speed_limit_enabled: false,
            speed_limit_mbps: None,
            status: LicenseStatus::Used,
            used_by: Some("vip".to_string()),
            created_at: "2026-01-01 20:23".to_string(),
        },
        License {
            code: "KEY-5P4W-61NZ-2R7C".to_string(),
            duration_days: 30,
            quota_gb: 50,
            speed_limit_enabled: true,
            speed_limit_mbps: Some(100),
            status: LicenseStatus::Used,
            used_by: Some("demo".to_string()),
            created_at: "2026-12-10 10:15".to_string(),
        },
        License {
            code: "KEY-0X9Q-11VE-7T2B".to_string(),
            duration_days: 30,
            quota_gb: 50,
            speed_limit_enabled: false,
            speed_limit_mbps: None,
            status: LicenseStatus::Revoked,
            used_by: None,
            created_at: "2026-11-22 14:40".to_string(),
        },
    ];

    let gateways = vec![GatewayNode {
        host: config.listen_addr.to_string(),
        label: config.server_name.clone(),
        rtt_ms: 1,
        status: GatewayStatus::Healthy,
        protocol: "STP-1 (QUIC + TLS 1.3)".to_string(),
        last_checked_unix: now_unix_secs(),
    }];

    let audit_logs = VecDeque::from(vec![
        AuditLogEntry {
            id: "audit-1".to_string(),
            time: "2026-12-29 01:15".to_string(),
            operator: "HuMoLix".to_string(),
            action: "生成激活码".to_string(),
            target: "2 个激活码".to_string(),
            detail: "30/90 天配额批量生成".to_string(),
        },
        AuditLogEntry {
            id: "audit-2".to_string(),
            time: "2026-12-28 16:40".to_string(),
            operator: "admin".to_string(),
            action: "封禁账号".to_string(),
            target: "zhangsan".to_string(),
            detail: "授权已到期，已封禁登录权限".to_string(),
        },
    ]);

    DbData {
        users,
        roles: default_roles(),
        licenses,
        devices: Vec::new(),
        gateways,
        sessions: Vec::new(),
        audit_logs,
        audit_seq: 2,
    }
}
