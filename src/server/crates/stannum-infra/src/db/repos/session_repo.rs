use std::sync::Arc;

use async_trait::async_trait;
use stannum_app::SessionRepo;
use stannum_domain::{now_unix_secs, DomainError, DomainResult, SessionRecord, SessionStatus};

use crate::db::Database;

pub struct JsonSessionRepo(pub Arc<Database>);

#[async_trait]
impl SessionRepo for JsonSessionRepo {
    async fn list_all(&self) -> DomainResult<Vec<SessionRecord>> {
        let guard = self
            .0
            .inner
            .read()
            .map_err(|_| DomainError::Internal("db lock poisoned".to_string()))?;
        Ok(guard.sessions.clone())
    }

    async fn list_by_user(&self, username: &str) -> DomainResult<Vec<SessionRecord>> {
        let guard = self
            .0
            .inner
            .read()
            .map_err(|_| DomainError::Internal("db lock poisoned".to_string()))?;
        Ok(guard
            .sessions
            .iter()
            .filter(|s| s.username == username)
            .cloned()
            .collect())
    }

    async fn cleanup_stale(&self, max_idle_secs: u64) -> DomainResult<usize> {
        let cutoff = now_unix_secs().saturating_sub(max_idle_secs);
        let cleaned = {
            let mut guard = self
                .0
                .inner
                .write()
                .map_err(|_| DomainError::Internal("db lock poisoned".to_string()))?;
            let before = guard.sessions.len();
            guard
                .sessions
                .retain(|s| s.status == SessionStatus::Active && s.last_active_unix >= cutoff);
            before.saturating_sub(guard.sessions.len())
        };
        if cleaned > 0 {
            self.0.persist();
        }
        Ok(cleaned)
    }
}
