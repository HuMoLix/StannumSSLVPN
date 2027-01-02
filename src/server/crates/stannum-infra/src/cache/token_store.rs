use std::sync::Arc;

use async_trait::async_trait;
use rusqlite::{params, OptionalExtension};
use stannum_app::TokenStore;
use stannum_domain::{now_unix_secs, DomainError, DomainResult};

use crate::db::{u64_to_i64, Database};

pub struct SqliteTokenStore(pub Arc<Database>);

#[async_trait]
impl TokenStore for SqliteTokenStore {
    async fn revoke(&self, jti: &str, expires_at_unix: u64) -> DomainResult<()> {
        let conn = self.0.lock_conn()?;
        conn.execute(
            "INSERT INTO revoked_tokens (jti, expires_at_unix)
             VALUES (?1, ?2)
             ON CONFLICT(jti) DO UPDATE SET expires_at_unix = excluded.expires_at_unix",
            params![jti, u64_to_i64(expires_at_unix)],
        )
        .map_err(|e| DomainError::Internal(format!("sqlite revoke token failed: {e}")))?;
        Ok(())
    }

    async fn is_revoked(&self, jti: &str) -> DomainResult<bool> {
        let now = u64_to_i64(now_unix_secs());
        let conn = self.0.lock_conn()?;
        let found: Option<i64> = conn
            .query_row(
                "SELECT 1 FROM revoked_tokens WHERE jti = ?1 AND expires_at_unix > ?2",
                params![jti, now],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| DomainError::Internal(format!("sqlite check revoked token failed: {e}")))?;
        Ok(found.is_some())
    }

    async fn prune_expired(&self, now_unix: u64) -> DomainResult<usize> {
        let conn = self.0.lock_conn()?;
        let affected = conn
            .execute(
                "DELETE FROM revoked_tokens WHERE expires_at_unix <= ?1",
                params![u64_to_i64(now_unix)],
            )
            .map_err(|e| DomainError::Internal(format!("sqlite prune tokens failed: {e}")))?;
        Ok(affected)
    }
}
