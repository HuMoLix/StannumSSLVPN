mod jobs;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use stannum_app::NoopTunnelControlPort;
use stannum_infra::{telemetry, InfraRuntime, ServerConfig};
use tokio::time::interval;
use tracing::info;

#[tokio::main]
async fn main() {
    telemetry::init_tracing("info");

    let env_name = std::env::var("STANNUM_ENV").unwrap_or_else(|_| "development".to_string());
    let config_dir = PathBuf::from("config");
    let cfg = if config_dir.join("default.toml").exists() {
        ServerConfig::load_layered(&config_dir, &env_name).unwrap_or_default()
    } else {
        ServerConfig::default()
    };

    let period = Duration::from_secs(cfg.worker_interval_secs.max(10));
    let runtime = InfraRuntime::build(cfg, Arc::new(NoopTunnelControlPort));
    info!(interval_secs = period.as_secs(), "stannum-worker started");

    let mut tick = interval(period);
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

    loop {
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {
                info!("stannum-worker shutting down");
                break;
            }
            _ = tick.tick() => {
                jobs::session_cleanup::run(&runtime.services).await;
                jobs::quota_reset::run(&runtime.services).await;
                jobs::gateway_health::run(&runtime.services).await;
                jobs::audit_archive::run(&runtime.services).await;
            }
        }
    }
}
