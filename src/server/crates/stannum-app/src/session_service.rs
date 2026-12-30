use std::sync::Arc;

use stannum_domain::{is_admin_role, DomainError, DomainResult, SessionRecord, ROLE_SUPER_ADMIN};

use crate::audit_service::AuditService;
use crate::ports::{SessionRepo, TunnelControlPort, UserRepo};

pub struct SessionService {
    sessions: Arc<dyn SessionRepo>,
    users: Arc<dyn UserRepo>,
    tunnel: Arc<dyn TunnelControlPort>,
    audit: Arc<AuditService>,
}

impl SessionService {
    pub fn new(
        sessions: Arc<dyn SessionRepo>,
        users: Arc<dyn UserRepo>,
        tunnel: Arc<dyn TunnelControlPort>,
        audit: Arc<AuditService>,
    ) -> Self {
        Self {
            sessions,
            users,
            tunnel,
            audit,
        }
    }

    pub async fn list_all_sessions(&self) -> DomainResult<Vec<SessionRecord>> {
        let live = self.tunnel.list_live_sessions().await;
        if !live.is_empty() {
            return Ok(live);
        }
        self.sessions.list_all().await
    }

    pub async fn list_user_sessions(&self, username: &str) -> DomainResult<Vec<SessionRecord>> {
        let live = self.tunnel.list_live_sessions().await;
        let filtered: Vec<SessionRecord> =
            live.into_iter().filter(|s| s.username == username).collect();
        if !filtered.is_empty() {
            return Ok(filtered);
        }
        self.sessions.list_by_user(username).await
    }

    pub async fn kick_user(
        &self,
        operator_username: &str,
        operator_role: &str,
        target_username: &str,
    ) -> DomainResult<usize> {
        let target = self
            .users
            .find_by_username(target_username)
            .await?
            .ok_or_else(|| DomainError::NotFound("未找到该用户".to_string()))?;

        if operator_role != ROLE_SUPER_ADMIN
            && is_admin_role(&target.role)
            && target_username != operator_username
        {
            return Err(DomainError::Forbidden(
                "普通管理员无权下线管理员或超级管理员".to_string(),
            ));
        }

        let kicked = self
            .tunnel
            .kick_user(target_username, "管理员强制下线")
            .await;
        let _ = self
            .audit
            .record(
                operator_username,
                "强制下线",
                target_username,
                &format!("已断开 {kicked} 个会话"),
            )
            .await;
        Ok(kicked)
    }

    pub async fn kick_session(&self, operator_username: &str, session_id: &str) -> DomainResult<bool> {
        let ok = self
            .tunnel
            .kick_session(session_id, "管理员强制下线")
            .await;
        if ok {
            let _ = self
                .audit
                .record(operator_username, "强制下线", session_id, "已断开目标会话")
                .await;
        }
        Ok(ok)
    }

    pub async fn cleanup_stale(&self, max_idle_secs: u64) -> DomainResult<usize> {
        self.sessions.cleanup_stale(max_idle_secs).await
    }
}
