use std::sync::Arc;

use async_trait::async_trait;
use rusqlite::params;
use stannum_app::AuditRepo;
use stannum_domain::{AuditLogEntry, DomainError, DomainResult};

use crate::db::Database;

pub struct SqliteAuditRepo(pub Arc<Database>);

#[async_trait]
impl AuditRepo for SqliteAuditRepo {
    async fn push(&self, entry: AuditLogEntry) -> DomainResult<()> {
        let conn = self.0.lock_conn()?;
        conn.execute(
            "INSERT INTO audit_logs (id, time, operator, action, target, detail)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                entry.id,
                entry.time,
                entry.operator,
                entry.action,
                entry.target,
                entry.detail,
            ],
        )
        .map_err(|e| DomainError::Internal(format!("sqlite insert audit log failed: {e}")))?;
        Ok(())
    }

    async fn list_recent(&self, limit: usize) -> DomainResult<Vec<AuditLogEntry>> {
        let conn = self.0.lock_conn()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, time, operator, action, target, detail
                 FROM audit_logs ORDER BY seq DESC LIMIT ?1",
            )
            .map_err(|e| DomainError::Internal(format!("sqlite prepare list audit logs: {e}")))?;
        let rows = stmt
            .query_map(params![limit.min(1000) as i64], |r| {
                Ok(AuditLogEntry {
                    id: r.get(0)?,
                    time: r.get(1)?,
                    operator: r.get(2)?,
                    action: r.get(3)?,
                    target: r.get(4)?,
                    detail: r.get(5)?,
                })
            })
            .map_err(|e| DomainError::Internal(format!("sqlite list audit logs: {e}")))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(
                row.map_err(|e| DomainError::Internal(format!("sqlite read audit row: {e}")))?,
            );
        }
        Ok(out)
    }

    async fn next_id(&self) -> DomainResult<String> {
        Ok(self.0.next_audit_id())
    }

    async fn archive_excess(&self, keep: usize) -> DomainResult<usize> {
        let conn = self.0.lock_conn()?;
        let affected = conn
            .execute(
                "DELETE FROM audit_logs WHERE seq NOT IN (
                    SELECT seq FROM audit_logs ORDER BY seq DESC LIMIT ?1
                )",
                params![keep as i64],
            )
            .map_err(|e| DomainError::Internal(format!("sqlite archive audit logs: {e}")))?;
        Ok(affected)
    }
}
