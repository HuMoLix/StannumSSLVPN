use std::sync::Arc;

use stannum_domain::{format_clock_label, AuditLogEntry, DomainResult};

use crate::ports::AuditRepo;

pub struct AuditService {
    repo: Arc<dyn AuditRepo>,
}

impl AuditService {
    pub fn new(repo: Arc<dyn AuditRepo>) -> Self {
        Self { repo }
    }

    pub async fn record(
        &self,
        operator: &str,
        action: &str,
        target: &str,
        detail: &str,
    ) -> DomainResult<()> {
        let id = self.repo.next_id().await?;
        let entry = AuditLogEntry {
            id,
            time: format_clock_label(),
            operator: operator.to_string(),
            action: action.to_string(),
            target: target.to_string(),
            detail: detail.to_string(),
        };
        self.repo.push(entry).await
    }

    pub async fn list(&self, limit: usize) -> DomainResult<Vec<AuditLogEntry>> {
        self.repo.list_recent(limit.clamp(1, 500)).await
    }

    pub async fn archive_excess(&self, keep: usize) -> DomainResult<usize> {
        self.repo.archive_excess(keep).await
    }
}
