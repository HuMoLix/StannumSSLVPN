mod common;

use axum::http::{Method, StatusCode};
use stannum_api::RunningApiGateway;
use stannum_infra::ServerConfig;

#[tokio::test]
async fn gateway_runs_init_preflight_and_exposes_summary_in_readyz() {
    let mut cfg = ServerConfig::default();
    cfg.listen_addr = "127.0.0.1:0".parse().unwrap();
    cfg.api_listen_addr = None;
    cfg.tun_enabled = false;
    cfg.skip_init_check = false;
    cfg.strict_init_check = false;
    cfg.database_path = None;
    cfg.rate_limit_rpm = 10_000;

    let gw = RunningApiGateway::start(cfg)
        .await
        .expect("gateway with non-strict init preflight should start");
    let report = gw
        .init_report
        .as_ref()
        .expect("init_report should be populated when skip_init_check=false");
    assert!(!report.platform.pretty_name.is_empty());

    let router = common::app_router(&gw);
    let (status, body) =
        common::json_request(&router, &gw.api_enc_pubkey, Method::GET, "/readyz", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "success");
    assert_eq!(body["code"], 200);
    assert!(body["timestamp"].as_u64().unwrap() > 1_000_000_000_000);
    assert_eq!(body["data"]["status"], "ready");
    assert_eq!(body["data"]["init"]["platform"], report.platform.pretty_name);
    assert_eq!(body["data"]["init"]["overall"], report.overall.as_str());
    assert_eq!(body["data"]["init"]["warnings"], report.warning_count());
    assert_eq!(body["data"]["init"]["errors"], report.error_count());

    gw.shutdown().await;
}

#[tokio::test]
async fn strict_init_rejects_invalid_transport_configuration() {
    let mut cfg = ServerConfig::default();
    cfg.listen_addr = "127.0.0.1:0".parse().unwrap();
    cfg.api_listen_addr = None;
    cfg.enable_quic = false;
    cfg.enable_tls_tcp = false;
    cfg.tun_enabled = false;
    cfg.skip_init_check = false;
    cfg.strict_init_check = true;
    cfg.database_path = None;

    let res = RunningApiGateway::start(cfg).await;
    let err = match res {
        Ok(_) => panic!("strict init must fail when both transports are disabled"),
        Err(err) => err,
    };
    assert!(
        err.contains("strict mode"),
        "unexpected strict init error message: {err}"
    );
}
