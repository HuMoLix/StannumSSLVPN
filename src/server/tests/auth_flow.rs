mod common;

use std::sync::Arc;

use axum::http::{Method, StatusCode};
use serde_json::json;
use stannum_core::tunnel::{authenticate_remote, probe_server_hi, TunnelDialConfig};
use stannum_infra::ServerConfig;
use stannum_protocol::{
    build_server_tls_config, derive_password_key, TlsVerificationPolicy, ALPN_HTTP11,
    PROTOCOL_VERSION, STANNUM_PROTOCOL_NAME, STANNUM_SERVER_SERVICE,
};
use stannum_tunnel::cert::load_or_generate_identity;
use stannum_tunnel::TunnelServerConfig;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio_rustls::TlsAcceptor;

#[tokio::test]
async fn e2e_api_hi_valid_server_and_compatible_version() {
    let mut cfg = ServerConfig::default();
    cfg.server_version = "v202612300549a".to_string();
    cfg.min_client_version = "v202601010000a".to_string();
    cfg.latest_client_version = "v202612300549a".to_string();
    let gw = common::start_test_gateway(cfg).await;

    let policy = TlsVerificationPolicy::PinnedOnly {
        sha256: gw.cert_sha256,
    };
    let outcome = probe_server_hi(&gw.local_addr.to_string(), &policy, "v202612300549a")
        .await
        .expect("stannum-api /api/hi should succeed over TLS 1.3");

    assert_eq!(outcome.hi.service, STANNUM_SERVER_SERVICE);
    assert_eq!(outcome.hi.protocol, STANNUM_PROTOCOL_NAME);
    assert_eq!(outcome.hi.protocol_version, PROTOCOL_VERSION);
    assert_eq!(outcome.hi.server_version, "v202612300549a");
    assert!(!outcome.update_available);

    // Confirm STP-1 tunnel auth shares the exact same TLS 1.3 port via ALPN.
    let dial = TunnelDialConfig {
        server: gw.local_addr.to_string(),
        username: "HuMoLix".to_string(),
        pw_key: derive_password_key("HuMoLix", "123456"),
        machine_id: "SN-TEST-API".to_string(),
        requested_mtu: 1420,
        enable_padding: true,
        tls_policy: policy,
        allow_tcp_fallback: true,
        configure_routes: false,
    };
    assert!(authenticate_remote(&dial).await.unwrap().ok);

    gw.shutdown().await;
}

#[tokio::test]
async fn e2e_api_hi_rejects_non_stannum_server() {
    let identity = load_or_generate_identity(&TunnelServerConfig::default()).unwrap();
    let tls_cfg = build_server_tls_config(identity.certs, identity.key, &[ALPN_HTTP11]).unwrap();
    let acceptor = TlsAcceptor::from(Arc::new(tls_cfg));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    let fake = tokio::spawn(async move {
        if let Ok((tcp, _)) = listener.accept().await {
            if let Ok(mut tls) = acceptor.accept(tcp).await {
                let mut buf = [0u8; 1024];
                let _ = tls.read(&mut buf).await;
                let body = r#"{"hello":"world"}"#;
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = tls.write_all(resp.as_bytes()).await;
                let _ = tls.flush().await;
                let _ = tls.shutdown().await;
            }
        }
    });

    let policy = TlsVerificationPolicy::PinnedOnly {
        sha256: identity.sha256,
    };
    let err = probe_server_hi(&addr.to_string(), &policy, "v202612300549a")
        .await
        .expect_err("non-Stannum server must be rejected");
    assert!(err.contains("StannumVPN"));
    let _ = fake.await;
}

#[tokio::test]
async fn e2e_api_hi_blocks_outdated_client_below_min_version() {
    let mut cfg = ServerConfig::default();
    cfg.min_client_version = "v209912312359z".to_string();
    cfg.latest_client_version = "v209912312359z".to_string();
    let gw = common::start_test_gateway(cfg).await;

    let policy = TlsVerificationPolicy::PinnedOnly {
        sha256: gw.cert_sha256,
    };
    let err = probe_server_hi(&gw.local_addr.to_string(), &policy, "v202612300549a")
        .await
        .expect_err("client below min version must be blocked");
    assert!(err.contains("版本过低"));
    assert_eq!(gw.sessions.count(), 0);

    gw.shutdown().await;
}

#[tokio::test]
async fn e2e_api_hi_reports_optional_update_when_below_latest() {
    let mut cfg = ServerConfig::default();
    cfg.min_client_version = "v202601010000a".to_string();
    cfg.latest_client_version = "v209912312359z".to_string();
    let gw = common::start_test_gateway(cfg).await;

    let policy = TlsVerificationPolicy::PinnedOnly {
        sha256: gw.cert_sha256,
    };
    let outcome = probe_server_hi(&gw.local_addr.to_string(), &policy, "v202612300549a")
        .await
        .expect("compatible client should be allowed");
    assert!(outcome.update_available);
    assert_eq!(outcome.latest_version_display, "v209912312359z");

    gw.shutdown().await;
}

#[tokio::test]
async fn e2e_api_hi_anti_mitm_pin_mismatch_rejected() {
    let gw = common::start_test_gateway(ServerConfig::default()).await;
    let wrong_pin = TlsVerificationPolicy::PinnedOnly { sha256: [0xEE; 32] };
    let err = probe_server_hi(&gw.local_addr.to_string(), &wrong_pin, "v202612300549a")
        .await
        .expect_err("wrong SHA-256 pin must be rejected");
    assert!(err.contains("TLS") || err.contains("pin") || err.contains("中间人"));
    gw.shutdown().await;
}

#[tokio::test]
async fn http_auth_lifecycle_register_login_refresh_password_logout() {
    let gw = common::start_test_gateway(ServerConfig::default()).await;
    let router = common::app_router(&gw);

    // Health, readiness, OpenAPI, and `/api/hi`
    let (s, hi) = common::json_request(&router, Method::GET, "/api/hi", None, None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(hi["service"], STANNUM_SERVER_SERVICE);
    assert_eq!(common::json_request(&router, Method::GET, "/healthz", None, None).await.0, StatusCode::OK);
    assert_eq!(common::json_request(&router, Method::GET, "/readyz", None, None).await.0, StatusCode::OK);
    assert_eq!(common::json_request(&router, Method::GET, "/openapi.json", None, None).await.0, StatusCode::OK);

    // Register -> login -> profile
    let (s, reg) = common::json_request(
        &router,
        Method::POST,
        "/api/v1/auth/register",
        None,
        Some(json!({
            "username": "alice",
            "password": "Password1",
            "activationCode": "KEY-7A2E-91BC-4F0D"
        })),
    )
    .await;
    assert_eq!(s, StatusCode::CREATED, "register failed: {reg}");

    let (s, login) = common::json_request(
        &router,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({
            "username": "alice",
            "password": "Password1",
            "machineId": "SN-ALICE-01"
        })),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    let access = login["data"]["accessToken"].as_str().unwrap().to_string();
    let refresh = login["data"]["refreshToken"].as_str().unwrap().to_string();

    let (s, profile) =
        common::json_request(&router, Method::GET, "/api/v1/profile", Some(&access), None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(profile["data"]["username"], "alice");

    // Change password
    let (s, _) = common::json_request(
        &router,
        Method::POST,
        "/api/v1/auth/password",
        Some(&access),
        Some(json!({
            "currentPassword": "Password1",
            "newPassword": "Password2",
            "confirmPassword": "Password2"
        })),
    )
    .await;
    assert_eq!(s, StatusCode::OK);

    // Refresh rotates tokens
    let (s, refreshed) = common::json_request(
        &router,
        Method::POST,
        "/api/v1/auth/refresh",
        None,
        Some(json!({ "refreshToken": refresh })),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    let new_access = refreshed["data"]["accessToken"].as_str().unwrap().to_string();

    // Logout revokes token
    let (s, _) = common::json_request(
        &router,
        Method::POST,
        "/api/v1/auth/logout",
        Some(&new_access),
        Some(json!({})),
    )
    .await;
    assert_eq!(s, StatusCode::OK);

    let (s, _) =
        common::json_request(&router, Method::GET, "/api/v1/profile", Some(&new_access), None)
            .await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);

    gw.shutdown().await;
}
