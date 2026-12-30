use std::sync::Arc;

use stannum_domain::{now_unix_secs, DomainError, DomainResult, GatewayMetrics, GatewayNode, GatewayStatus};

use crate::ports::{GatewayRepo, GatewayStateCache, TunnelControlPort};

pub struct GatewayService {
    repo: Arc<dyn GatewayRepo>,
    cache: Arc<dyn GatewayStateCache>,
    tunnel: Arc<dyn TunnelControlPort>,
    server_version: String,
    started_at_unix: u64,
}

impl GatewayService {
    pub fn new(
        repo: Arc<dyn GatewayRepo>,
        cache: Arc<dyn GatewayStateCache>,
        tunnel: Arc<dyn TunnelControlPort>,
        server_version: String,
    ) -> Self {
        Self {
            repo,
            cache,
            tunnel,
            server_version,
            started_at_unix: now_unix_secs(),
        }
    }

    pub async fn list_gateways(&self) -> DomainResult<Vec<GatewayNode>> {
        self.repo.list_all().await
    }

    pub async fn upsert_gateway(&self, mut node: GatewayNode) -> DomainResult<GatewayNode> {
        if node.host.trim().is_empty() {
            return Err(DomainError::Validation("网关地址不能为空".to_string()));
        }
        node.last_checked_unix = now_unix_secs();
        self.repo.upsert(node.clone()).await?;
        Ok(node)
    }

    pub async fn delete_gateway(&self, host: &str) -> DomainResult<()> {
        if !self.repo.delete(host).await? {
            return Err(DomainError::NotFound("未找到该网关节点".to_string()));
        }
        Ok(())
    }

    pub async fn system_metrics(&self, gateway_host: &str) -> DomainResult<GatewayMetrics> {
        let (online, rx, tx, tun_enabled, cert_sha256) = self.tunnel.server_runtime_metrics().await;
        let metrics = GatewayMetrics {
            gateway_host: gateway_host.to_string(),
            protocol: "STP-1 (QUIC + TLS 1.3)".to_string(),
            online_tunnels: online,
            peak_tunnels: online,
            total_rx_bytes: rx,
            total_tx_bytes: tx,
            server_version: self.server_version.clone(),
            uptime_secs: now_unix_secs().saturating_sub(self.started_at_unix),
            tun_enabled,
            cert_sha256,
        };
        let _ = self.cache.set_metrics(metrics.clone()).await;
        Ok(metrics)
    }

    pub async fn refresh_health(&self) -> DomainResult<usize> {
        let nodes = self.repo.list_all().await?;
        let now = now_unix_secs();
        for mut node in nodes.clone() {
            node.status = GatewayStatus::Healthy;
            node.last_checked_unix = now;
            self.repo.upsert(node).await?;
        }
        Ok(nodes.len())
    }
}
