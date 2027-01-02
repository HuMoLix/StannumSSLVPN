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

    let args: Vec<String> = std::env::args().collect();
    let mut env_name = std::env::var("STANNUM_ENV").unwrap_or_else(|_| "development".to_string());
    let mut config_file: Option<PathBuf> = None;
    let mut config_dir: Option<PathBuf> = None;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--env" if i + 1 < args.len() => {
                env_name = args[i + 1].clone();
                i += 2;
            }
            "--config" if i + 1 < args.len() => {
                config_file = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--config-dir" if i + 1 < args.len() => {
                config_dir = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            _ => {
                i += 1;
            }
        }
    }

    let cfg = if let Some(path) = config_file {
        match ServerConfig::load_from_file(&path) {
            Ok(c) => c,
            Err(err) => {
                eprintln!("Config error: {err}");
                std::process::exit(1);
            }
        }
    } else if let Some(dir) = config_dir {
        ServerConfig::load_layered(&dir, &env_name).unwrap_or_default()
    } else {
        let default_dir = PathBuf::from("config");
        if default_dir.join("default.toml").exists() {
            ServerConfig::load_layered(&default_dir, &env_name).unwrap_or_default()
        } else {
            ServerConfig::default()
        }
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
