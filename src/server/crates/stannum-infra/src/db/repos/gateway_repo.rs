use std::sync::Arc;

use async_trait::async_trait;
use rusqlite::params;
use stannum_app::GatewayRepo;
use stannum_domain::{DomainError, DomainResult, GatewayNode, GatewayStatus};

use crate::db::{i64_to_u64, u64_to_i64, Database};

pub struct SqliteGatewayRepo(pub Arc<Database>);

fn status_to_str(status: GatewayStatus) -> &'static str {
    match status {
        GatewayStatus::Healthy => "healthy",
        GatewayStatus::Degraded => "degraded",
        GatewayStatus::Offline => "offline",
    }
}

fn str_to_status(raw: &str) -> GatewayStatus {
    match raw {
        "degraded" => GatewayStatus::Degraded,
        "offline" => GatewayStatus::Offline,
        _ => GatewayStatus::Healthy,
    }
}

#[async_trait]
impl GatewayRepo for SqliteGatewayRepo {
    async fn list_all(&self) -> DomainResult<Vec<GatewayNode>> {
        let conn = self.0.lock_conn()?;
        let mut stmt = conn
            .prepare(
                "SELECT host, label, rtt_ms, status, protocol, last_checked_unix
                 FROM gateways ORDER BY host ASC",
            )
            .map_err(|e| DomainError::Internal(format!("sqlite prepare list gateways: {e}")))?;
        let rows = stmt
            .query_map([], |r| {
                let status_raw: String = r.get(3)?;
                let last_i: i64 = r.get(5)?;
                Ok(GatewayNode {
                    host: r.get(0)?,
                    label: r.get(1)?,
                    rtt_ms: r.get::<_, i64>(2)?.max(0) as u32,
                    status: str_to_status(&status_raw),
                    protocol: r.get(4)?,
                    last_checked_unix: i64_to_u64(last_i),
                })
            })
            .map_err(|e| DomainError::Internal(format!("sqlite list gateways: {e}")))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(
                row.map_err(|e| DomainError::Internal(format!("sqlite read gateway row: {e}")))?,
            );
        }
        Ok(out)
    }

    async fn upsert(&self, node: GatewayNode) -> DomainResult<()> {
        let conn = self.0.lock_conn()?;
        conn.execute(
            "INSERT INTO gateways (host, label, rtt_ms, status, protocol, last_checked_unix)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(host) DO UPDATE SET
                label = excluded.label,
                rtt_ms = excluded.rtt_ms,
                status = excluded.status,
                protocol = excluded.protocol,
                last_checked_unix = excluded.last_checked_unix",
            params![
                node.host,
                node.label,
                i64::from(node.rtt_ms),
                status_to_str(node.status),
                node.protocol,
                u64_to_i64(node.last_checked_unix),
            ],
        )
        .map_err(|e| DomainError::Internal(format!("sqlite upsert gateway failed: {e}")))?;
        Ok(())
    }

    async fn delete(&self, host: &str) -> DomainResult<bool> {
        let conn = self.0.lock_conn()?;
        let affected = conn
            .execute(
                "DELETE FROM gateways WHERE host = ?1 COLLATE NOCASE",
                params![host],
            )
            .map_err(|e| DomainError::Internal(format!("sqlite delete gateway failed: {e}")))?;
        Ok(affected > 0)
    }
}
