use std::net::IpAddr;
use std::sync::Arc;

use stannum_domain::{now_unix_secs, DomainError, DomainResult, GatewayMetrics, GatewayNode, GatewayStatus};

use crate::audit_service::AuditService;
use crate::ports::{GatewayRepo, GatewayStateCache, ServerSettingsRepo, TunnelControlPort};

pub const SETTING_DNS_SERVERS: &str = "dns_servers";

pub struct GatewayService {
    repo: Arc<dyn GatewayRepo>,
    cache: Arc<dyn GatewayStateCache>,
    tunnel: Arc<dyn TunnelControlPort>,
    settings: Arc<dyn ServerSettingsRepo>,
    audit: Arc<AuditService>,
    server_version: String,
    started_at_unix: u64,
}

impl GatewayService {
    pub fn new(
        repo: Arc<dyn GatewayRepo>,
        cache: Arc<dyn GatewayStateCache>,
        tunnel: Arc<dyn TunnelControlPort>,
        settings: Arc<dyn ServerSettingsRepo>,
        audit: Arc<AuditService>,
        server_version: String,
    ) -> Self {
        Self {
            repo,
            cache,
            tunnel,
            settings,
            audit,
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

    pub async fn live_client_telemetry(&self) -> Vec<(String, String, f64, u32, u32)> {
        self.tunnel.live_client_telemetry().await
    }

    pub async fn get_dns_servers(&self) -> DomainResult<Vec<String>> {
        let live = self.tunnel.current_dns_servers().await;
        if !live.is_empty() {
            return Ok(live);
        }
        if let Some(raw) = self.settings.get(SETTING_DNS_SERVERS).await? {
            if let Ok(parsed) = serde_json::from_str::<Vec<String>>(&raw) {
                if !parsed.is_empty() {
                    return Ok(parsed);
                }
            }
        }
        Ok(Vec::new())
    }

    pub async fn update_dns_servers(
        &self,
        operator: &str,
        raw_servers: Vec<String>,
    ) -> DomainResult<Vec<String>> {
        let mut clean = Vec::new();
        for item in raw_servers {
            let trimmed = item.trim();
            if trimmed.is_empty() {
                continue;
            }
            let ip: IpAddr = trimmed.parse().map_err(|_| {
                DomainError::Validation(format!("无效的 DNS IP 地址：{trimmed}"))
            })?;
            if ip.is_unspecified() {
                return Err(DomainError::Validation(format!(
                    "DNS 地址不能为未指定地址：{trimmed}"
                )));
            }
            let canonical = ip.to_string();
            if !clean.iter().any(|existing: &String| existing == &canonical) {
                clean.push(canonical);
            }
        }
        if clean.is_empty() {
            return Err(DomainError::Validation(
                "至少需要配置 1 个 DNS 服务器地址".to_string(),
            ));
        }
        if clean.len() > 4 {
            return Err(DomainError::Validation(
                "最多允许配置 4 个 DNS 服务器地址".to_string(),
            ));
        }
        let encoded = serde_json::to_string(&clean)
            .map_err(|e| DomainError::Internal(format!("serialize dns_servers failed: {e}")))?;
        self.settings.set(SETTING_DNS_SERVERS, &encoded).await?;
        self.tunnel.set_dns_servers(clean.clone()).await;
        let _ = self
            .audit
            .record(operator, "更新客户端 DNS", "gateway", &clean.join(", "))
            .await;
        Ok(clean)
    }

    pub async fn system_metrics(&self, gateway_host: &str) -> DomainResult<GatewayMetrics> {
        let rt = self.tunnel.server_runtime_metrics().await;
        let dns_servers = self.get_dns_servers().await.unwrap_or_default();
        let metrics = GatewayMetrics {
            gateway_host: gateway_host.to_string(),
            protocol: "STP + WG (QUIC / TLS 1.3)".to_string(),
            online_tunnels: rt.online_tunnels,
            peak_tunnels: rt.peak_tunnels.max(rt.online_tunnels),
            total_rx_bytes: rt.total_rx_bytes,
            total_tx_bytes: rt.total_tx_bytes,
            total_up_kbps: rt.total_up_kbps,
            total_down_kbps: rt.total_down_kbps,
            cpu_usage_pct: rt.cpu_usage_pct,
            memory_used_mb: rt.memory_used_mb,
            memory_total_mb: rt.memory_total_mb,
            server_version: self.server_version.clone(),
            uptime_secs: now_unix_secs().saturating_sub(self.started_at_unix),
            tun_enabled: rt.tun_enabled,
            cert_sha256: rt.cert_sha256,
            spki_sha256: rt.spki_sha256,
            dns_servers,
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
