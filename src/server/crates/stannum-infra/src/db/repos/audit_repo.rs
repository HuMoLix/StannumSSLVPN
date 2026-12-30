use std::sync::Arc;

use async_trait::async_trait;
use stannum_app::AuditRepo;
use stannum_domain::{AuditLogEntry, DomainError, DomainResult};

use crate::db::Database;

pub struct JsonAuditRepo(pub Arc<Database>);

#[async_trait]
impl AuditRepo for JsonAuditRepo {
    async fn push(&self, entry: AuditLogEntry) -> DomainResult<()> {
        {
            let mut guard = self
                .0
                .inner
                .write()
                .map_err(|_| DomainError::Internal("db lock poisoned".to_string()))?;
            guard.audit_logs.push_front(entry);
            while guard.audit_logs.len() > 500 {
                guard.audit_logs.pop_back();
            }
        }
        self.0.persist();
        Ok(())
    }

    async fn list_recent(&self, limit: usize) -> DomainResult<Vec<AuditLogEntry>> {
        let guard = self
            .0
            .inner
            .read()
            .map_err(|_| DomainError::Internal("db lock poisoned".to_string()))?;
        Ok(guard.audit_logs.iter().take(limit).cloned().collect())
    }

    async fn next_id(&self) -> DomainResult<String> {
        let mut guard = self
            .0
            .inner
            .write()
            .map_err(|_| DomainError::Internal("db lock poisoned".to_string()))?;
        guard.audit_seq = guard.audit_seq.saturating_add(1);
        Ok(format!("audit-{}", guard.audit_seq))
    }

    async fn archive_excess(&self, keep: usize) -> DomainResult<usize> {
        let mut guard = self
            .0
            .inner
            .write()
            .map_err(|_| DomainError::Internal("db lock poisoned".to_string()))?;
        let mut removed = 0usize;
        while guard.audit_logs.len() > keep {
            guard.audit_logs.pop_back();
            removed += 1;
        }
        Ok(removed)
    }
}
