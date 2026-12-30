use std::path::PathBuf;

use stannum_tunnel::init::{self, InitOptions};
use stannum_tunnel::{TunnelServer, TunnelServerConfig};
use tracing::{info, warn};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let args: Vec<String> = std::env::args().collect();
    let mut config_path: Option<PathBuf> = None;
    let mut listen_override: Option<String> = None;
    let mut tun_override: Option<bool> = None;
    let mut strict_init_override: Option<bool> = None;
    let mut skip_init_check = false;
    let mut check_only = false;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--config" if i + 1 < args.len() => {
                config_path = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--listen" if i + 1 < args.len() => {
                listen_override = Some(args[i + 1].clone());
                i += 2;
            }
            "--tun" => {
                tun_override = Some(true);
                i += 1;
            }
            "--no-tun" => {
                tun_override = Some(false);
                i += 1;
            }
            "--strict-init" => {
                strict_init_override = Some(true);
                i += 1;
            }
            "--skip-init-check" => {
                skip_init_check = true;
                i += 1;
            }
            "--check-only" => {
                check_only = true;
                i += 1;
            }
            "--dev" => {
                i += 1;
            }
            other => {
                warn!("unknown CLI argument: {other}");
                i += 1;
            }
        }
    }

    let mut cfg = if let Some(path) = config_path {
        match TunnelServerConfig::load_from_toml(&path) {
            Ok(c) => c,
            Err(err) => {
                eprintln!("Config error: {err}");
                std::process::exit(1);
            }
        }
    } else {
        TunnelServerConfig::default()
    };

    if let Some(listen) = listen_override {
        cfg.listen_addr = listen.parse().expect("invalid --listen socket address");
    }
    if let Some(tun) = tun_override {
        cfg.tun_enabled = tun;
    }
    if let Some(strict) = strict_init_override {
        cfg.strict_init_check = strict;
    }
    if skip_init_check {
        cfg.skip_init_check = true;
    }

    if !cfg.skip_init_check || check_only {
        let opts = InitOptions::from_tunnel_config(&cfg);
        let result = init::init(&opts);
        if check_only {
            let report = match &result {
                Ok(r) => r,
                Err(e) => &e.report,
            };
            print!("{}", report.format_human());
            std::process::exit(if report.has_errors() { 1 } else { 0 });
        }
        if let Err(err) = result {
            eprint!("{}", err.report.format_human());
            eprintln!("Init preflight failed: {err}");
            std::process::exit(1);
        }
        // Avoid running init() a second time inside TunnelServer::start.
        cfg.skip_init_check = true;
    }

    let server = match TunnelServer::start(cfg).await {
        Ok(s) => s,
        Err(err) => {
            eprintln!("Failed to start stannum-tunnel: {err}");
            std::process::exit(1);
        }
    };

    println!("============================================================");
    println!("Stannum SSLVPN STP-1 Data Plane running (standalone)");
    println!("  Listen (UDP QUIC + TCP TLS 1.3): {}", server.local_addr);
    println!("  TLS Cert SHA-256 Pin:            {}", server.cert_sha256_hex);
    println!("  Note: External HTTP APIs (/api/hi, /api/v1/*) are served by `stannum-api`.");
    println!("  Press Ctrl+C to stop.");
    println!("============================================================");

    let _ = tokio::signal::ctrl_c().await;
    info!("shutdown signal received, draining sessions...");
    server.shutdown().await;
}
