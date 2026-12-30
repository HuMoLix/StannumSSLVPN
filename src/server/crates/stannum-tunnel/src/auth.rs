use std::collections::HashMap;
use std::sync::RwLock;

use stannum_protocol::{
    compute_client_auth_proof, compute_server_auth_proof, constant_time_eq, derive_password_key,
    AuthRequest,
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
    fn deduct_quota(&self, username: &str, bytes: u64) -> (u64, bool, bool);

    /// Returns `(remaining_bytes, unlimited, speed_limit_mbps)`.
    fn get_quota(&self, username: &str) -> (u64, bool, Option<u32>);
}

#[derive(Debug, Clone)]
pub struct UserRecord {
    pub username: String,
    pub pw_key: [u8; 32],
    pub role: String,
    pub unlimited: bool,
    pub remaining_bytes: u64,
    pub days_remaining: i32,
    pub expires_at: String,
    pub speed_limit_mbps: Option<u32>,
    pub banned: bool,
    pub max_device_count: u32,
    pub unbind_quota: u32,
}

#[derive(Debug, Clone)]
pub struct VerifiedUser {
    pub username: String,
    pub server_proof: [u8; 32],
    pub role: String,
    pub unlimited: bool,
    pub remaining_bytes: u64,
    pub days_remaining: i32,
    pub expires_at: String,
    pub speed_limit_mbps: Option<u32>,
    pub max_device_count: u32,
    pub unbind_quota: u32,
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
                    remaining_bytes: cfg.quota_bytes,
                    days_remaining: cfg.days_remaining,
                    expires_at: cfg.expires_at.clone(),
                    speed_limit_mbps: cfg.speed_limit_mbps,
                    banned: cfg.banned,
                    max_device_count: cfg.max_device_count,
                    unbind_quota: cfg.unbind_quota,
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
            return Err("该账号已被封禁".to_string());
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
            speed_limit_mbps: user.speed_limit_mbps,
            max_device_count: user.max_device_count,
            unbind_quota: user.unbind_quota,
        })
    }

    fn deduct_quota(&self, username: &str, bytes: u64) -> (u64, bool, bool) {
        let Ok(mut guard) = self.users.write() else {
            return (0, false, false);
        };
        let Some(user) = guard.get_mut(username) else {
            return (0, false, true);
        };
        if user.unlimited {
            return (0, true, false);
        }
        user.remaining_bytes = user.remaining_bytes.saturating_sub(bytes);
        let exhausted = user.remaining_bytes == 0;
        (user.remaining_bytes, false, exhausted)
    }

    fn get_quota(&self, username: &str) -> (u64, bool, Option<u32>) {
        let Ok(guard) = self.users.read() else {
            return (0, false, None);
        };
        guard
            .get(username)
            .map(|u| (u.remaining_bytes, u.unlimited, u.speed_limit_mbps))
            .unwrap_or((0, false, None))
    }
}
