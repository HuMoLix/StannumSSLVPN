use std::sync::Arc;

use async_trait::async_trait;
use stannum_app::RoleRepo;
use stannum_domain::{DomainError, DomainResult, RoleInfo};

use crate::db::Database;

pub struct JsonRoleRepo(pub Arc<Database>);

#[async_trait]
impl RoleRepo for JsonRoleRepo {
    async fn list_all(&self) -> DomainResult<Vec<RoleInfo>> {
        let guard = self
            .0
            .inner
            .read()
            .map_err(|_| DomainError::Internal("db lock poisoned".to_string()))?;
        Ok(guard.roles.clone())
    }
}
