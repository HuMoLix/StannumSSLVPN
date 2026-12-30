use std::sync::RwLock;

use async_trait::async_trait;
use stannum_app::GatewayStateCache;
use stannum_domain::{DomainError, DomainResult, GatewayMetrics};

pub struct MemoryGatewayStateCache {
    metrics: RwLock<GatewayMetrics>,
}

impl MemoryGatewayStateCache {
    pub fn new(gateway_host: String, server_version: String) -> Self {
        Self {
            metrics: RwLock::new(GatewayMetrics {
                gateway_host,
                protocol: "STP-1 (QUIC + TLS 1.3)".to_string(),
                online_tunnels: 0,
                peak_tunnels: 0,
                total_rx_bytes: 0,
                total_tx_bytes: 0,
                server_version,
                uptime_secs: 0,
                tun_enabled: false,
                cert_sha256: String::new(),
            }),
        }
    }
}

#[async_trait]
impl GatewayStateCache for MemoryGatewayStateCache {
    async fn set_metrics(&self, metrics: GatewayMetrics) -> DomainResult<()> {
        let mut guard = self
            .metrics
            .write()
            .map_err(|_| DomainError::Internal("gateway cache lock poisoned".to_string()))?;
        *guard = metrics;
        Ok(())
    }

    async fn get_metrics(&self) -> DomainResult<GatewayMetrics> {
        self.metrics
            .read()
            .map(|g| g.clone())
            .map_err(|_| DomainError::Internal("gateway cache lock poisoned".to_string()))
    }
}
