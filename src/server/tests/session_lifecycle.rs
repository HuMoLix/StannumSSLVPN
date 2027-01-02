mod common;

use std::sync::Arc;
use std::time::Duration;

use axum::http::{Method, StatusCode};
use stannum_core::tunnel::{
    authenticate_remote, connect_with_device, probe_server_hi, ChannelDevice, PacketDevice,
    TransportKind, TunnelDialConfig, TunnelEvent,
};
use stannum_protocol::{derive_password_key, TlsVerificationPolicy};
use tokio::sync::mpsc;
use tokio::time::timeout;

#[tokio::test]
async fn api_kick_and_ban_control_live_quic_tunnel() {
    let gw = common::start_test_gateway(common::test_server_config()).await;
    let router = common::app_router(&gw);
    let policy = TlsVerificationPolicy::pinned_cert(gw.cert_sha256);

    // 1. Pre-login `/api/hi` probe served by `stannum-api`
    let probe = probe_server_hi(
        &gw.local_addr.to_string(),
        &policy,
        &gw.state.config.latest_client_version,
        "SN-DEMO-LIVE",
    )
    .await
    .expect("/api/hi probe should succeed");
    assert_eq!(probe.hi.service, "Stannum-SSLVPN");

    // 2. Establish live QUIC STP-1 tunnel on the exact same port
    let dial = TunnelDialConfig {
        server: gw.local_addr.to_string(),
        username: "demo".to_string(),
        pw_key: derive_password_key("demo", "123456"),
        machine_id: "SN-DEMO-LIVE".to_string(),
        requested_mtu: 1420,
        enable_padding: true,
        tls_policy: policy,
        allow_tcp_fallback: true,
        configure_routes: false,
        engine: stannum_core::tunnel::TunnelEngine::Stp1,
    };
    let (dev, _peer) = ChannelDevice::pair(64);
    let (ev_tx, mut ev_rx) = mpsc::channel(64);
    let handle = connect_with_device(
        dial.clone(),
        move |_| Ok(dev.clone() as Arc<dyn PacketDevice>),
        ev_tx,
    )
    .await
    .expect("live QUIC tunnel should connect");
    assert_eq!(handle.transport, TransportKind::Quic);

    // 3. Session visible in `stannum-api` `/api/v1/admin/sessions`
    let admin_tok = common::login_as(&router, &gw.api_enc_pubkey, "HuMoLix", "123456").await;
    let (s, sessions) = common::json_request(
        &router,
        &gw.api_enc_pubkey,
        Method::GET,
        "/api/v1/admin/sessions",
        Some(&admin_tok),
        None,
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(sessions["status"], "success");
    assert_eq!(sessions["code"], 200);
    assert!(sessions["timestamp"].as_u64().unwrap() > 1_000_000_000_000);
    assert_eq!(sessions["data"].as_array().unwrap().len(), 1);
    assert_eq!(sessions["data"][0]["username"], "demo");

    // 4. Kick via `stannum-api` terminates the live QUIC tunnel
    let (s, kick) = common::json_request(
        &router,
        &gw.api_enc_pubkey,
        Method::POST,
        "/api/v1/admin/users/demo/kick",
        Some(&admin_tok),
        None,
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(kick["data"]["kicked"], 1);

    let mut got_kick = false;
    let _ = timeout(Duration::from_secs(3), async {
        while let Some(ev) = ev_rx.recv().await {
            if matches!(ev, TunnelEvent::Kicked(_)) {
                got_kick = true;
                break;
            }
        }
    })
    .await;
    assert!(got_kick, "QUIC client must receive Kick from stannum-api");
    handle.disconnect().await;

    // 5. Ban via `stannum-api` immediately rejects subsequent STP-1 tunnel auth
    let (s, _) = common::json_request(
        &router,
        &gw.api_enc_pubkey,
        Method::POST,
        "/api/v1/admin/users/demo/toggle-status",
        Some(&admin_tok),
        None,
    )
    .await;
    assert_eq!(s, StatusCode::OK);

    let err = authenticate_remote(&dial)
        .await
        .expect_err("banned user must be rejected by tunnel data plane");
    assert!(err.contains("封禁"));

    gw.shutdown().await;
}
