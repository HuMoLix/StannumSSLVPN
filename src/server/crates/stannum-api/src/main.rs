use std::path::PathBuf;

use stannum_api::init::{self, InitOptions};
use stannum_api::RunningApiGateway;
use stannum_infra::{telemetry, ServerConfig};
use tracing::{info, warn};

#[tokio::main]
async fn main() {
    telemetry::init_tracing("info");

    let args: Vec<String> = std::env::args().collect();
    let mut env_name = std::env::var("STANNUM_ENV").unwrap_or_else(|_| "development".to_string());
    let mut config_dir: Option<PathBuf> = None;
    let mut config_file: Option<PathBuf> = None;
    let mut listen_override: Option<String> = None;
    let mut tun_override: Option<bool> = None;
    let mut strict_init_override: Option<bool> = None;
    let mut skip_init_check = false;
    let mut check_only = false;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--env" if i + 1 < args.len() => {
                env_name = args[i + 1].clone();
                i += 2;
            }
            "--config-dir" if i + 1 < args.len() => {
                config_dir = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--config" if i + 1 < args.len() => {
                config_file = Some(PathBuf::from(&args[i + 1]));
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
                env_name = "development".to_string();
                i += 1;
            }
            other => {
                warn!("unknown CLI argument: {other}");
                i += 1;
            }
        }
    }

    let mut cfg = if let Some(path) = config_file {
        match ServerConfig::load_from_file(&path) {
            Ok(c) => c,
            Err(err) => {
                eprintln!("Config error: {err}");
                std::process::exit(1);
            }
        }
    } else if let Some(dir) = config_dir {
        match ServerConfig::load_layered(&dir, &env_name) {
            Ok(c) => c,
            Err(err) => {
                eprintln!("Config error: {err}");
                std::process::exit(1);
            }
        }
    } else {
        let default_dir = PathBuf::from("config");
        if default_dir.join("default.toml").exists() {
            match ServerConfig::load_layered(&default_dir, &env_name) {
                Ok(c) => c,
                Err(err) => {
                    eprintln!("Config error: {err}");
                    std::process::exit(1);
                }
            }
        } else {
            let mut c = ServerConfig::default();
            c.apply_env_overrides();
            c
        }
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

    let preflight_report = if !cfg.skip_init_check || check_only {
        let opts = InitOptions {
            env_name: cfg.env.clone(),
            listen_addr: cfg.listen_addr,
            enable_quic: cfg.enable_quic,
            enable_tls_tcp: cfg.enable_tls_tcp,
            tun_enabled: cfg.tun_enabled,
            tun_name: cfg.tun_name.clone(),
            subnet_cidr: cfg.subnet_cidr.clone(),
            strict: cfg.strict_init_check,
        };
        let result = init::init(&opts);
        if check_only {
            let report = match &result {
                Ok(r) => r,
                Err(e) => &e.report,
            };
            print!("{}", report.format_human());
            std::process::exit(if report.has_errors() { 1 } else { 0 });
        }
        match result {
            Ok(report) => Some(report),
            Err(err) => {
                eprint!("{}", err.report.format_human());
                eprintln!("Init preflight failed: {err}");
                std::process::exit(1);
            }
        }
    } else {
        None
    };

    let gateway = match RunningApiGateway::start_with_report(cfg, preflight_report).await {
        Ok(g) => g,
        Err(err) => {
            eprintln!("Failed to start stannum-api gateway: {err}");
            std::process::exit(1);
        }
    };

    println!("============================================================");
    println!("Stannum SSLVPN Unified API + STP-1 Gateway running");
    println!("  Unified Port (QUIC + TLS 1.3 API/TCP): {}", gateway.local_addr);
    println!("  Discovery Probe (TLS 1.3):             https://{}/api/hi", gateway.local_addr);
    println!("  REST API Base (TLS 1.3):               https://{}/api/v1", gateway.local_addr);
    if let Some(plain) = gateway.plain_api_addr {
        println!("  Local HTTP API Listener:               http://{plain}");
    }
    println!("  TLS Cert SHA-256 Pin:                  {}", gateway.cert_sha256_hex);
    if let Some(report) = &gateway.init_report {
        println!(
            "  Preflight Init Check:                  {} ({}, warnings={}, errors={})",
            report.overall.label(),
            report.platform.pretty_name,
            report.warning_count(),
            report.error_count()
        );
    }
    println!("  Default Accounts:                      HuMoLix / admin / vip / demo (pwd: 123456)");
    println!("  Press Ctrl+C to stop.");
    println!("============================================================");

    let _ = tokio::signal::ctrl_c().await;
    info!("shutdown signal received, draining API and STP-1 tunnel...");
    gateway.shutdown().await;
}
