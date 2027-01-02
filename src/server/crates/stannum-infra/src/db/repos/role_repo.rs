use std::sync::Arc;

use async_trait::async_trait;
use stannum_app::RoleRepo;
use stannum_domain::{DomainError, DomainResult, RoleInfo};

use crate::db::Database;

pub struct SqliteRoleRepo(pub Arc<Database>);

#[async_trait]
impl RoleRepo for SqliteRoleRepo {
    async fn list_all(&self) -> DomainResult<Vec<RoleInfo>> {
        let conn = self.0.lock_conn()?;
        let mut stmt = conn
            .prepare(
                "SELECT name, description, unlimited, unbind_quota, is_admin
                 FROM roles ORDER BY rowid ASC",
            )
            .map_err(|e| DomainError::Internal(format!("sqlite prepare list roles: {e}")))?;
        let rows = stmt
            .query_map([], |r| {
                let unl_i: i64 = r.get(2)?;
                let admin_i: i64 = r.get(4)?;
                Ok(RoleInfo {
                    name: r.get(0)?,
                    description: r.get(1)?,
                    unlimited: unl_i != 0,
                    unbind_quota: r.get::<_, i64>(3)?.max(0) as u32,
                    is_admin: admin_i != 0,
                })
            })
            .map_err(|e| DomainError::Internal(format!("sqlite list roles: {e}")))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(
                row.map_err(|e| DomainError::Internal(format!("sqlite read role row: {e}")))?,
            );
        }
        Ok(out)
    }
}
