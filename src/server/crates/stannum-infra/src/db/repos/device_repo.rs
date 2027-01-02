use std::sync::Arc;

use async_trait::async_trait;
use rusqlite::params;
use stannum_app::DeviceRepo;
use stannum_domain::{DeviceBinding, DomainError, DomainResult};

use crate::db::Database;

pub struct SqliteDeviceRepo(pub Arc<Database>);

fn parse_device_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<DeviceBinding> {
    let bound_i: i64 = row.get(2)?;
    Ok(DeviceBinding {
        username: row.get(0)?,
        machine_id: row.get(1)?,
        bound: bound_i != 0,
        last_seen_at: row.get(3)?,
    })
}

#[async_trait]
impl DeviceRepo for SqliteDeviceRepo {
    async fn list_by_user(&self, username: &str) -> DomainResult<Vec<DeviceBinding>> {
        let conn = self.0.lock_conn()?;
        let mut stmt = conn
            .prepare(
                "SELECT username, machine_id, bound, last_seen_at
                 FROM devices WHERE username = ?1 ORDER BY last_seen_at DESC",
            )
            .map_err(|e| DomainError::Internal(format!("sqlite prepare list user devices: {e}")))?;
        let rows = stmt
            .query_map(params![username], parse_device_row)
            .map_err(|e| DomainError::Internal(format!("sqlite list user devices: {e}")))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(
                row.map_err(|e| DomainError::Internal(format!("sqlite read device row: {e}")))?,
            );
        }
        Ok(out)
    }

    async fn list_all(&self) -> DomainResult<Vec<DeviceBinding>> {
        let conn = self.0.lock_conn()?;
        let mut stmt = conn
            .prepare(
                "SELECT username, machine_id, bound, last_seen_at
                 FROM devices ORDER BY last_seen_at DESC",
            )
            .map_err(|e| DomainError::Internal(format!("sqlite prepare list devices: {e}")))?;
        let rows = stmt
            .query_map([], parse_device_row)
            .map_err(|e| DomainError::Internal(format!("sqlite list devices: {e}")))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(
                row.map_err(|e| DomainError::Internal(format!("sqlite read device row: {e}")))?,
            );
        }
        Ok(out)
    }

    async fn upsert(&self, binding: DeviceBinding) -> DomainResult<()> {
        let conn = self.0.lock_conn()?;
        conn.execute(
            "INSERT INTO devices (username, machine_id, bound, last_seen_at)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(username, machine_id) DO UPDATE SET
                bound = excluded.bound,
                last_seen_at = excluded.last_seen_at",
            params![
                binding.username,
                binding.machine_id,
                i64::from(binding.bound),
                binding.last_seen_at,
            ],
        )
        .map_err(|e| DomainError::Internal(format!("sqlite upsert device failed: {e}")))?;
        Ok(())
    }

    async fn unbind_user_devices(&self, username: &str) -> DomainResult<usize> {
        let conn = self.0.lock_conn()?;
        let affected = conn
            .execute(
                "UPDATE devices SET bound = 0 WHERE username = ?1 AND bound != 0",
                params![username],
            )
            .map_err(|e| DomainError::Internal(format!("sqlite unbind devices failed: {e}")))?;
        Ok(affected)
    }
}
