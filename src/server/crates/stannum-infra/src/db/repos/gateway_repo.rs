use std::sync::Arc;

use async_trait::async_trait;
use stannum_app::GatewayRepo;
use stannum_domain::{DomainError, DomainResult, GatewayNode};

use crate::db::Database;

pub struct JsonGatewayRepo(pub Arc<Database>);

#[async_trait]
impl GatewayRepo for JsonGatewayRepo {
    async fn list_all(&self) -> DomainResult<Vec<GatewayNode>> {
        let guard = self
            .0
            .inner
            .read()
            .map_err(|_| DomainError::Internal("db lock poisoned".to_string()))?;
        Ok(guard.gateways.clone())
    }

    async fn upsert(&self, node: GatewayNode) -> DomainResult<()> {
        {
            let mut guard = self
                .0
                .inner
                .write()
                .map_err(|_| DomainError::Internal("db lock poisoned".to_string()))?;
            if let Some(slot) = guard
                .gateways
                .iter_mut()
                .find(|g| g.host.eq_ignore_ascii_case(&node.host))
            {
                *slot = node;
            } else {
                guard.gateways.push(node);
            }
        }
        self.0.persist();
        Ok(())
    }

    async fn delete(&self, host: &str) -> DomainResult<bool> {
        let removed = {
            let mut guard = self
                .0
                .inner
                .write()
                .map_err(|_| DomainError::Internal("db lock poisoned".to_string()))?;
            let before = guard.gateways.len();
            guard.gateways.retain(|g| !g.host.eq_ignore_ascii_case(host));
            before != guard.gateways.len()
        };
        if removed {
            self.0.persist();
        }
        Ok(removed)
    }
}
