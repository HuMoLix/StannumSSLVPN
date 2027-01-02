use std::sync::Arc;

use async_trait::async_trait;
use rusqlite::params;
use stannum_app::SessionRepo;
use stannum_domain::{now_unix_secs, DomainError, DomainResult, SessionRecord, SessionStatus};

use crate::db::{i64_to_u64, u64_to_i64, Database};

pub struct SqliteSessionRepo(pub Arc<Database>);

fn str_to_status(raw: &str) -> SessionStatus {
    match raw {
        "closed" => SessionStatus::Closed,
        "kicked" => SessionStatus::Kicked,
        _ => SessionStatus::Active,
    }
}

fn parse_session_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<SessionRecord> {
    let status_raw: String = row.get(4)?;
    Ok(SessionRecord {
        session_id: row.get(0)?,
        username: row.get(1)?,
        virtual_ip: row.get(2)?,
        transport: row.get(3)?,
        status: str_to_status(&status_raw),
        rx_bytes: i64_to_u64(row.get(5)?),
        tx_bytes: i64_to_u64(row.get(6)?),
        connected_at_unix: i64_to_u64(row.get(7)?),
        last_active_unix: i64_to_u64(row.get(8)?),
    })
}

#[async_trait]
impl SessionRepo for SqliteSessionRepo {
    async fn list_all(&self) -> DomainResult<Vec<SessionRecord>> {
        let conn = self.0.lock_conn()?;
        let mut stmt = conn
            .prepare(
                "SELECT session_id, username, virtual_ip, transport, status, rx_bytes, tx_bytes,
                        connected_at_unix, last_active_unix
                 FROM sessions ORDER BY connected_at_unix DESC",
            )
            .map_err(|e| DomainError::Internal(format!("sqlite prepare list sessions: {e}")))?;
        let rows = stmt
            .query_map([], parse_session_row)
            .map_err(|e| DomainError::Internal(format!("sqlite list sessions: {e}")))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(
                row.map_err(|e| DomainError::Internal(format!("sqlite read session row: {e}")))?,
            );
        }
        Ok(out)
    }

    async fn list_by_user(&self, username: &str) -> DomainResult<Vec<SessionRecord>> {
        let conn = self.0.lock_conn()?;
        let mut stmt = conn
            .prepare(
                "SELECT session_id, username, virtual_ip, transport, status, rx_bytes, tx_bytes,
                        connected_at_unix, last_active_unix
                 FROM sessions WHERE username = ?1 ORDER BY connected_at_unix DESC",
            )
            .map_err(|e| {
                DomainError::Internal(format!("sqlite prepare list user sessions: {e}"))
            })?;
        let rows = stmt
            .query_map(params![username], parse_session_row)
            .map_err(|e| DomainError::Internal(format!("sqlite list user sessions: {e}")))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(
                row.map_err(|e| DomainError::Internal(format!("sqlite read session row: {e}")))?,
            );
        }
        Ok(out)
    }

    async fn cleanup_stale(&self, max_idle_secs: u64) -> DomainResult<usize> {
        let cutoff = u64_to_i64(now_unix_secs().saturating_sub(max_idle_secs));
        let conn = self.0.lock_conn()?;
        let affected = conn
            .execute(
                "DELETE FROM sessions WHERE status != 'active' OR last_active_unix < ?1",
                params![cutoff],
            )
            .map_err(|e| DomainError::Internal(format!("sqlite cleanup sessions failed: {e}")))?;
        Ok(affected)
    }
}
