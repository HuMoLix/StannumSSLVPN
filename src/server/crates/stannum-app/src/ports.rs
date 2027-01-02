use async_trait::async_trait;
use stannum_domain::{
    AuditLogEntry, ClientVersionContext, DeviceBinding, DomainResult, GatewayMetrics, GatewayNode,
    License, ReleaseCheckInfo, RoleInfo, ServerHiInfo, SessionRecord, TokenClaims, TokenKind,
    TokenPair, User,
};

#[async_trait]
pub trait UserRepo: Send + Sync {
    async fn find_by_username(&self, username: &str) -> DomainResult<Option<User>>;
    async fn list_all(&self) -> DomainResult<Vec<User>>;
    async fn insert(&self, user: User) -> DomainResult<()>;
    async fn update(&self, user: User) -> DomainResult<()>;
    async fn count_by_role(&self, role: &str) -> DomainResult<usize>;
}

#[async_trait]
pub trait RoleRepo: Send + Sync {
    async fn list_all(&self) -> DomainResult<Vec<RoleInfo>>;
}

#[async_trait]
pub trait LicenseRepo: Send + Sync {
    async fn find_by_code(&self, code: &str) -> DomainResult<Option<License>>;
    async fn list_all(&self) -> DomainResult<Vec<License>>;
    async fn list_by_user(&self, username: &str) -> DomainResult<Vec<License>>;
    async fn insert_front(&self, license: License) -> DomainResult<()>;
    async fn update(&self, license: License) -> DomainResult<()>;
    async fn claim_unused(&self, code: &str, username: &str) -> DomainResult<Option<License>>;
    async fn release_claim(&self, code: &str, username: &str) -> DomainResult<()>;
    async fn delete_by_code(&self, code: &str) -> DomainResult<bool>;
}

#[async_trait]
pub trait DeviceRepo: Send + Sync {
    async fn list_by_user(&self, username: &str) -> DomainResult<Vec<DeviceBinding>>;
    async fn list_all(&self) -> DomainResult<Vec<DeviceBinding>>;
    async fn upsert(&self, binding: DeviceBinding) -> DomainResult<()>;
    async fn unbind_user_devices(&self, username: &str) -> DomainResult<usize>;
}

#[async_trait]
pub trait GatewayRepo: Send + Sync {
    async fn list_all(&self) -> DomainResult<Vec<GatewayNode>>;
    async fn upsert(&self, node: GatewayNode) -> DomainResult<()>;
    async fn delete(&self, host: &str) -> DomainResult<bool>;
}

#[async_trait]
pub trait SessionRepo: Send + Sync {
    async fn list_all(&self) -> DomainResult<Vec<SessionRecord>>;
    async fn list_by_user(&self, username: &str) -> DomainResult<Vec<SessionRecord>>;
    async fn cleanup_stale(&self, max_idle_secs: u64) -> DomainResult<usize>;
}

#[async_trait]
pub trait AuditRepo: Send + Sync {
    async fn push(&self, entry: AuditLogEntry) -> DomainResult<()>;
    async fn list_recent(&self, limit: usize) -> DomainResult<Vec<AuditLogEntry>>;
    async fn next_id(&self) -> DomainResult<String>;
    async fn archive_excess(&self, keep: usize) -> DomainResult<usize>;
}

#[async_trait]
pub trait TokenStore: Send + Sync {
    async fn revoke(&self, jti: &str, expires_at_unix: u64) -> DomainResult<()>;
    async fn is_revoked(&self, jti: &str) -> DomainResult<bool>;
    async fn prune_expired(&self, now_unix: u64) -> DomainResult<usize>;
}

#[async_trait]
pub trait RateLimiter: Send + Sync {
    async fn check(&self, key: &str) -> DomainResult<()>;
}

#[async_trait]
pub trait GatewayStateCache: Send + Sync {
    async fn set_metrics(&self, metrics: GatewayMetrics) -> DomainResult<()>;
    async fn get_metrics(&self) -> DomainResult<GatewayMetrics>;
}

#[async_trait]
pub trait ServerSettingsRepo: Send + Sync {
    async fn get(&self, key: &str) -> DomainResult<Option<String>>;
    async fn set(&self, key: &str, value: &str) -> DomainResult<()>;
}

pub trait PasswordHasher: Send + Sync {
    fn derive_key(&self, username: &str, password: &str) -> [u8; 32];
    fn verify_key(&self, expected: &[u8; 32], candidate: &[u8; 32]) -> bool;
}

pub trait TokenCodec: Send + Sync {
    fn issue_pair(&self, username: &str, role: &str) -> DomainResult<TokenPair>;
    fn verify(&self, token: &str, expected_kind: TokenKind) -> DomainResult<TokenClaims>;
}

pub trait TotpVerifier: Send + Sync {
    fn verify_code(&self, secret: &str, code: &str, now_unix: u64) -> bool;
}

pub trait ReleaseProvider: Send + Sync {
    fn server_hi(&self, ctx: &ClientVersionContext) -> ServerHiInfo;
    fn check_update(&self, ctx: &ClientVersionContext) -> ReleaseCheckInfo;
}

#[derive(Debug, Clone, Default)]
pub struct RuntimeMetricsSnapshot {
    pub online_tunnels: u32,
    pub peak_tunnels: u32,
    pub total_rx_bytes: u64,
    pub total_tx_bytes: u64,
    pub total_up_kbps: f64,
    pub total_down_kbps: f64,
    pub cpu_usage_pct: f64,
    pub memory_used_mb: u64,
    pub memory_total_mb: u64,
    pub tun_enabled: bool,
    pub cert_sha256: String,
    pub spki_sha256: String,
}

#[async_trait]
pub trait TunnelControlPort: Send + Sync {
    async fn list_live_sessions(&self) -> Vec<SessionRecord>;
    async fn kick_user(&self, username: &str, reason: &str) -> usize;
    async fn kick_session(&self, session_id: &str, reason: &str) -> bool;
    async fn server_runtime_metrics(&self) -> RuntimeMetricsSnapshot;
    async fn current_dns_servers(&self) -> Vec<String> {
        Vec::new()
    }
    async fn set_dns_servers(&self, _servers: Vec<String>) {}
    async fn active_user_devices(&self) -> Vec<(String, String)> {
        Vec::new()
    }
    async fn live_client_telemetry(&self) -> Vec<(String, String, f64, u32, u32)> {
        Vec::new()
    }
}

pub struct NoopTunnelControlPort;

#[async_trait]
impl TunnelControlPort for NoopTunnelControlPort {
    async fn list_live_sessions(&self) -> Vec<SessionRecord> {
        Vec::new()
    }

    async fn kick_user(&self, _username: &str, _reason: &str) -> usize {
        0
    }

    async fn kick_session(&self, _session_id: &str, _reason: &str) -> bool {
        false
    }

    async fn server_runtime_metrics(&self) -> RuntimeMetricsSnapshot {
        RuntimeMetricsSnapshot::default()
    }
}
