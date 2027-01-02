use std::sync::Arc;

use async_trait::async_trait;
use rusqlite::{params, OptionalExtension};
use stannum_app::UserRepo;
use stannum_domain::{DomainError, DomainResult, User};

use crate::db::{parse_user_row, status_to_str, Database};

pub struct SqliteUserRepo(pub Arc<Database>);

#[async_trait]
impl UserRepo for SqliteUserRepo {
    async fn find_by_username(&self, username: &str) -> DomainResult<Option<User>> {
        let conn = self.0.lock_conn()?;
        conn.query_row(
            "SELECT username, pw_key, role, status, unlimited, remaining_bytes, days_remaining,
                    expires_at, speed_limit_mbps, max_device_count, bound_device_count,
                    unbind_quota, unbind_remaining, totp_secret, created_at, devices_json
             FROM users WHERE username = ?1",
            params![username],
            parse_user_row,
        )
        .optional()
        .map_err(|e| DomainError::Internal(format!("sqlite query user failed: {e}")))
    }

    async fn list_all(&self) -> DomainResult<Vec<User>> {
        let conn = self.0.lock_conn()?;
        let mut stmt = conn
            .prepare(
                "SELECT username, pw_key, role, status, unlimited, remaining_bytes, days_remaining,
                        expires_at, speed_limit_mbps, max_device_count, bound_device_count,
                        unbind_quota, unbind_remaining, totp_secret, created_at, devices_json
                 FROM users ORDER BY username ASC",
            )
            .map_err(|e| DomainError::Internal(format!("sqlite prepare list users failed: {e}")))?;
        let rows = stmt
            .query_map([], parse_user_row)
            .map_err(|e| DomainError::Internal(format!("sqlite list users failed: {e}")))?;
        let mut users = Vec::new();
        for row in rows {
            users.push(
                row.map_err(|e| DomainError::Internal(format!("sqlite read user row failed: {e}")))?,
            );
        }
        Ok(users)
    }

    async fn insert(&self, user: User) -> DomainResult<()> {
        let conn = self.0.lock_conn()?;
        let devices_json = serde_json::to_string(&user.devices)
            .map_err(|e| DomainError::Internal(format!("serialize user devices failed: {e}")))?;
        let res = conn.execute(
            "INSERT INTO users (
                username, pw_key, role, status, unlimited, remaining_bytes, days_remaining,
                expires_at, speed_limit_mbps, max_device_count, bound_device_count,
                unbind_quota, unbind_remaining, totp_secret, created_at, devices_json
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
            params![
                user.username,
                user.pw_key.as_slice(),
                user.role,
                status_to_str(user.status),
                i64::from(user.unlimited),
                user.remaining_bytes.to_string(),
                user.days_remaining,
                user.expires_at,
                user.speed_limit_override_mbs.map(i64::from),
                i64::from(user.max_device_count),
                i64::from(user.bound_device_count),
                i64::from(user.unbind_quota),
                i64::from(user.unbind_remaining),
                user.totp_secret,
                user.created_at,
                devices_json,
            ],
        );
        match res {
            Ok(_) => Ok(()),
            Err(rusqlite::Error::SqliteFailure(err, _))
                if err.code == rusqlite::ErrorCode::ConstraintViolation =>
            {
                Err(DomainError::Conflict("该账号已存在".to_string()))
            }
            Err(e) => Err(DomainError::Internal(format!("sqlite insert user failed: {e}"))),
        }
    }

    async fn update(&self, user: User) -> DomainResult<()> {
        let conn = self.0.lock_conn()?;
        let devices_json = serde_json::to_string(&user.devices)
            .map_err(|e| DomainError::Internal(format!("serialize user devices failed: {e}")))?;
        conn.execute(
            "INSERT INTO users (
                username, pw_key, role, status, unlimited, remaining_bytes, days_remaining,
                expires_at, speed_limit_mbps, max_device_count, bound_device_count,
                unbind_quota, unbind_remaining, totp_secret, created_at, devices_json
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)
            ON CONFLICT(username) DO UPDATE SET
                pw_key = excluded.pw_key,
                role = excluded.role,
                status = excluded.status,
                unlimited = excluded.unlimited,
                remaining_bytes = excluded.remaining_bytes,
                days_remaining = excluded.days_remaining,
                expires_at = excluded.expires_at,
                speed_limit_mbps = excluded.speed_limit_mbps,
                max_device_count = excluded.max_device_count,
                bound_device_count = excluded.bound_device_count,
                unbind_quota = excluded.unbind_quota,
                unbind_remaining = excluded.unbind_remaining,
                totp_secret = excluded.totp_secret,
                devices_json = excluded.devices_json",
            params![
                user.username,
                user.pw_key.as_slice(),
                user.role,
                status_to_str(user.status),
                i64::from(user.unlimited),
                user.remaining_bytes.to_string(),
                user.days_remaining,
                user.expires_at,
                user.speed_limit_override_mbs.map(i64::from),
                i64::from(user.max_device_count),
                i64::from(user.bound_device_count),
                i64::from(user.unbind_quota),
                i64::from(user.unbind_remaining),
                user.totp_secret,
                user.created_at,
                devices_json,
            ],
        )
        .map_err(|e| DomainError::Internal(format!("sqlite update user failed: {e}")))?;
        Ok(())
    }

    async fn count_by_role(&self, role: &str) -> DomainResult<usize> {
        let conn = self.0.lock_conn()?;
        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM users WHERE role = ?1",
                params![role],
                |r| r.get(0),
            )
            .map_err(|e| DomainError::Internal(format!("sqlite count users failed: {e}")))?;
        Ok(count.max(0) as usize)
    }
}
