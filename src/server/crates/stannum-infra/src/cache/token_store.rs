use std::collections::HashMap;
use std::sync::RwLock;

use async_trait::async_trait;
use stannum_app::TokenStore;
use stannum_domain::{DomainError, DomainResult};

#[derive(Default)]
pub struct MemoryTokenStore {
    revoked: RwLock<HashMap<String, u64>>,
}

#[async_trait]
impl TokenStore for MemoryTokenStore {
    async fn revoke(&self, jti: &str, expires_at_unix: u64) -> DomainResult<()> {
        let mut map = self
            .revoked
            .write()
            .map_err(|_| DomainError::Internal("token store lock poisoned".to_string()))?;
        map.insert(jti.to_string(), expires_at_unix);
        Ok(())
    }

    async fn is_revoked(&self, jti: &str) -> DomainResult<bool> {
        let map = self
            .revoked
            .read()
            .map_err(|_| DomainError::Internal("token store lock poisoned".to_string()))?;
        Ok(map.contains_key(jti))
    }

    async fn prune_expired(&self, now_unix: u64) -> DomainResult<usize> {
        let mut map = self
            .revoked
            .write()
            .map_err(|_| DomainError::Internal("token store lock poisoned".to_string()))?;
        let before = map.len();
        map.retain(|_, exp| *exp > now_unix);
        Ok(before.saturating_sub(map.len()))
    }
}
