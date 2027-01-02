use std::collections::HashMap;
use std::sync::RwLock;

use stannum_protocol::{
    compute_client_auth_proof, compute_server_auth_proof, constant_time_eq, derive_password_key,
    AuthRequest, ClientTelemetryReport,
};

use crate::config::UserAccountConfig;

/// Pluggable authentication and quota backend used by the STP-1 tunnel data plane.
/// In unified deployments, `stannum-api` supplies an adapter backed by `stannum-infra`'s database.
pub trait TunnelAuthBackend: Send + Sync {
    fn verify_channel_bound_auth(
        &self,
        req: &AuthRequest,
        channel_binding: &[u8; 32],
        server_nonce: &[u8; 32],
    ) -> Result<VerifiedUser, String>;

    /// Deducts transferred bytes and returns `(remaining_bytes, unlimited, exhausted)`.
    fn deduct_quota(&self, username: &str, bytes: u64) -> (i128, bool, bool);

    /// Returns `(remaining_bytes, unlimited, speed_limit_mbs)`.
    fn get_quota(&self, username: &str) -> (i128, bool, Option<u32>);

    /// Flushes any buffered quota deductions for `username` to persistent storage.
    fn flush_quota(&self, _username: &str) {}

    /// Updates live connection state (`isActived`) for a user's bound device.
    fn on_session_state(&self, _username: &str, _machine_id: &str, _active: bool) {}

    /// Persists a client behavior audit and resource usage report.
    fn on_telemetry_report(
        &self,
        _username: &str,
        _machine_id: &str,
        _report: &ClientTelemetryReport,
    ) {
    }
}

#[derive(Debug, Clone)]
pub struct UserRecord {
    pub username: String,
    pub pw_key: [u8; 32],
    pub role: String,
    pub unlimited: bool,
    pub remaining_bytes: i128,
    pub days_remaining: i32,
    pub expires_at: String,
    pub speed_limit_mbs: Option<u32>,
    pub banned: bool,
    pub max_device_count: u32,
    pub bound_device_count: u32,
    pub unbind_quota: u32,
    pub unbind_remaining: u32,
}

#[derive(Debug, Clone)]
pub struct VerifiedUser {
    pub username: String,
    pub server_proof: [u8; 32],
    pub role: String,
    pub unlimited: bool,
    pub remaining_bytes: i128,
    pub days_remaining: i32,
    pub expires_at: String,
    pub speed_limit_mbs: Option<u32>,
    pub max_device_count: u32,
    pub bound_device_count: u32,
    pub unbind_quota: u32,
    pub unbind_remaining: u32,
}

pub struct UserStore {
    users: RwLock<HashMap<String, UserRecord>>,
}

impl UserStore {
    pub fn from_configs(configs: &[UserAccountConfig]) -> Self {
        let mut map = HashMap::with_capacity(configs.len());
        for cfg in configs {
            let pw_key = derive_password_key(&cfg.username, &cfg.password);
            map.insert(
                cfg.username.clone(),
                UserRecord {
                    username: cfg.username.clone(),
                    pw_key,
                    role: cfg.role.clone(),
                    unlimited: cfg.unlimited,
                    remaining_bytes: cfg.quota_bytes as i128,
                    days_remaining: cfg.days_remaining,
                    expires_at: cfg.expires_at.clone(),
                    speed_limit_mbs: cfg.speed_limit_mbps,
                    banned: cfg.banned,
                    max_device_count: cfg.max_device_count,
                    bound_device_count: 1,
                    unbind_quota: cfg.unbind_quota,
                    unbind_remaining: cfg.unbind_quota,
                },
            );
        }
        Self {
            users: RwLock::new(map),
        }
    }

    pub fn set_banned(&self, username: &str, banned: bool) -> bool {
        let Ok(mut guard) = self.users.write() else {
            return false;
        };
        if let Some(user) = guard.get_mut(username) {
            user.banned = banned;
            true
        } else {
            false
        }
    }
}

impl TunnelAuthBackend for UserStore {
    fn verify_channel_bound_auth(
        &self,
        req: &AuthRequest,
        channel_binding: &[u8; 32],
        server_nonce: &[u8; 32],
    ) -> Result<VerifiedUser, String> {
        let guard = self
            .users
            .read()
            .map_err(|_| "用户认证服务不可用".to_string())?;
        let user = guard
            .get(&req.username)
            .ok_or_else(|| "账号或密码错误".to_string())?;

        let expected = compute_client_auth_proof(
            &user.pw_key,
            channel_binding,
            server_nonce,
            &req.client_nonce,
            &req.machine_id,
        );
        if !constant_time_eq(&expected, &req.auth_proof) {
            return Err("账号或密码错误".to_string());
        }
        if user.banned {
            return Err("该用户已经在该服务器上被封禁，请联系管理员".to_string());
        }

        let server_proof = compute_server_auth_proof(
            &user.pw_key,
            channel_binding,
            &req.client_nonce,
            server_nonce,
        );
        Ok(VerifiedUser {
            username: user.username.clone(),
            server_proof,
            role: user.role.clone(),
            unlimited: user.unlimited,
            remaining_bytes: user.remaining_bytes,
            days_remaining: user.days_remaining,
            expires_at: user.expires_at.clone(),
            speed_limit_mbs: user.speed_limit_mbs,
            max_device_count: user.max_device_count,
            bound_device_count: user.bound_device_count,
            unbind_quota: user.unbind_quota,
            unbind_remaining: user.unbind_remaining,
        })
    }

    fn deduct_quota(&self, username: &str, bytes: u64) -> (i128, bool, bool) {
        let Ok(mut guard) = self.users.write() else {
            return (0, false, false);
        };
        let Some(user) = guard.get_mut(username) else {
            return (0, false, true);
        };
        if user.unlimited {
            return (user.remaining_bytes, true, false);
        }
        user.remaining_bytes = user.remaining_bytes.saturating_sub(bytes as i128);
        let exhausted = user.remaining_bytes <= 0;
        (user.remaining_bytes, false, exhausted)
    }

    fn get_quota(&self, username: &str) -> (i128, bool, Option<u32>) {
        let Ok(guard) = self.users.read() else {
            return (0, false, None);
        };
        guard
            .get(username)
            .map(|u| (u.remaining_bytes, u.unlimited, u.speed_limit_mbs))
            .unwrap_or((0, false, None))
    }
}
