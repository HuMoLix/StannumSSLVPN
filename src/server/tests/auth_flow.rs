mod common;

use std::sync::Arc;

use axum::http::{Method, StatusCode};
use serde_json::json;
use stannum_core::tunnel::{
    authenticate_remote, check_server_update, probe_server_hi, TunnelDialConfig,
};
use stannum_infra::ServerConfig;
use stannum_protocol::{
    api_channel_binding_context, api_channel_binding_label, build_client_tls_config,
    build_server_tls_config, cert_spki_sha256, compute_api_cb_sig, derive_password_key,
    now_unix_ms, random_nonce_hex, EnvelopeSession, ForceUpdateReason, TlsVerificationPolicy,
    ALPN_H2, ALPN_HTTP11, ENVELOPE_ALG_V1, HEADER_CB_SIG, HEADER_CLIENT_FP,
    HEADER_CLIENT_VERSION, HEADER_ENVELOPE_AAD_TAG, HEADER_ENVELOPE_ALG, HEADER_ENVELOPE_EPK,
    HEADER_NONCE, HEADER_PROTOCOL_VERSION, HEADER_TIMESTAMP, HTTP2_CLIENT_PREFACE,
    PROTOCOL_VERSION, STANNUM_PROTOCOL_NAME, STANNUM_SERVER_SERVICE,
};
use stannum_tunnel::cert::load_or_generate_identity;
use stannum_tunnel::TunnelServerConfig;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio_rustls::rustls::pki_types::ServerName;
use tokio_rustls::{TlsAcceptor, TlsConnector};

#[tokio::test]
async fn e2e_api_hi_valid_server_and_compatible_version() {
    let mut cfg = common::test_server_config();
    cfg.server_version = "v202612300549a".to_string();
    cfg.min_client_version = "v202601010000a".to_string();
    cfg.latest_client_version = "v202612300549a".to_string();
    let gw = common::start_test_gateway(cfg).await;

    let policy = TlsVerificationPolicy::pinned_cert(gw.cert_sha256);
    let outcome = probe_server_hi(
        &gw.local_addr.to_string(),
        &policy,
        "v202612300549a",
        "SN-TEST-FP",
    )
    .await
    .expect("stannum-api /api/hi should succeed over TLS 1.3");

    assert_eq!(outcome.hi.service, STANNUM_SERVER_SERVICE);
    assert_eq!(outcome.hi.protocol, STANNUM_PROTOCOL_NAME);
    assert_eq!(outcome.hi.protocol_version, PROTOCOL_VERSION);
    assert_eq!(outcome.hi.server_version, "v202612300549a");
    assert_eq!(outcome.hi.spki_sha256, gw.spki_sha256_hex);
    assert_eq!(outcome.hi.api_enc_alg, ENVELOPE_ALG_V1);
    assert_eq!(outcome.api_enc_pubkey, gw.api_enc_pubkey);
    assert!(!outcome.update_available);
    assert!(!outcome.force_update);
    assert!(outcome.clock_skew_ms.abs() <= 5_000);

    // Confirm STP-1 v2 tunnel auth shares the exact same TLS 1.3 port via ALPN.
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
        engine: stannum_core::tunnel::TunnelEngine::Stp1,
    };
    assert!(authenticate_remote(&dial).await.unwrap().ok);

    gw.shutdown().await;
}

#[tokio::test]
async fn e2e_spki_primary_and_backup_pin_rotation() {
    let gw = common::start_test_gateway(ServerConfig::default()).await;
    assert_eq!(
        cert_spki_sha256(&[]).is_err(),
        true,
        "empty cert bytes must fail SPKI parse"
    );

    // Backup dummy pin + real current SPKI pin must succeed (zero-downtime rotation).
    let backup_policy = TlsVerificationPolicy::pinned_spki(vec![[0xAA; 32], gw.spki_sha256]);
    let outcome = probe_server_hi(
        &gw.local_addr.to_string(),
        &backup_policy,
        &gw.state.config.latest_client_version,
        "SN-SPKI-ROTATE",
    )
    .await
    .expect("SPKI pin list containing real SPKI must succeed");
    assert_eq!(outcome.hi.spki_sha256, gw.spki_sha256_hex);

    // Wrong SPKI pin must be rejected in TLS 1.3 handshake.
    let wrong_policy = TlsVerificationPolicy::pinned_spki(vec![[0xBB; 32]]);
    let err = probe_server_hi(
        &gw.local_addr.to_string(),
        &wrong_policy,
        &gw.state.config.latest_client_version,
        "SN-SPKI-BAD",
    )
    .await
    .expect_err("wrong SPKI pin must fail");
    assert!(err.contains("SPKI") || err.contains("pin") || err.contains("TLS") || err.contains("中间人"));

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

    let policy = TlsVerificationPolicy::pinned_cert(identity.sha256);
    let err = probe_server_hi(&addr.to_string(), &policy, "v202612300549a", "SN-TEST-FP")
        .await
        .expect_err("non-Stannum server must be rejected");
    assert!(
        err.contains("/api/hi error: json schema invalid"),
        "unexpected error: {err}"
    );
    let _ = fake.await;
}

#[tokio::test]
async fn e2e_api_hi_blocks_outdated_client_below_min_version() {
    let mut cfg = ServerConfig::default();
    cfg.min_client_version = "v209912312359z".to_string();
    cfg.latest_client_version = "v209912312359z".to_string();
    let gw = common::start_test_gateway(cfg).await;

    let policy = TlsVerificationPolicy::pinned_cert(gw.cert_sha256);
    let outcome = probe_server_hi(
        &gw.local_addr.to_string(),
        &policy,
        "v202612300549a",
        "SN-TEST-FP",
    )
    .await
    .expect("outdated client receives structured force_update ruling");
    assert!(outcome.update_available);
    assert!(outcome.force_update);
    assert_eq!(
        outcome.force_update_reason,
        Some(ForceUpdateReason::VersionTooOld)
    );
    assert_eq!(gw.sessions.count(), 0);

    gw.shutdown().await;
}

#[tokio::test]
async fn e2e_api_hi_reports_optional_update_when_below_latest() {
    let mut cfg = ServerConfig::default();
    cfg.min_client_version = "v202601010000a".to_string();
    cfg.latest_client_version = "v209912312359z".to_string();
    let gw = common::start_test_gateway(cfg).await;

    let policy = TlsVerificationPolicy::pinned_cert(gw.cert_sha256);
    let outcome = probe_server_hi(
        &gw.local_addr.to_string(),
        &policy,
        "v202612300549a",
        "SN-TEST-FP",
    )
    .await
    .expect("compatible client should be allowed");
    assert!(outcome.update_available);
    assert!(!outcome.force_update);
    assert_eq!(outcome.latest_version_display, "v209912312359z");

    gw.shutdown().await;
}

#[tokio::test]
async fn e2e_api_hi_anti_mitm_pin_mismatch_rejected() {
    let gw = common::start_test_gateway(ServerConfig::default()).await;
    let wrong_pin = TlsVerificationPolicy::pinned_cert([0xEE; 32]);
    let err = probe_server_hi(
        &gw.local_addr.to_string(),
        &wrong_pin,
        &gw.state.config.latest_client_version,
        "SN-TEST-FP",
    )
    .await
    .expect_err("wrong SHA-256 pin must be rejected");
    assert!(err.contains("TLS") || err.contains("pin") || err.contains("中间人"));
    gw.shutdown().await;
}

#[tokio::test]
async fn e2e_tls_channel_binding_and_replay_protection() {
    let gw = common::start_test_gateway(ServerConfig::default()).await;
    let policy = TlsVerificationPolicy::pinned_spki(vec![gw.spki_sha256]);

    // 1. Valid P0+P1 round-trip via client probe + encrypted update check succeeds.
    let probe = probe_server_hi(
        &gw.local_addr.to_string(),
        &policy,
        &gw.state.config.latest_client_version,
        "SN-P1-LIVE",
    )
    .await
    .expect("probe_server_hi should succeed");
    let upd = check_server_update(
        &gw.local_addr.to_string(),
        &policy,
        &gw.state.config.latest_client_version,
        "SN-P1-LIVE",
        probe.clock_skew_ms,
        &probe.api_enc_pubkey,
    )
    .await
    .expect("encrypted check_server_update should succeed");
    assert!(!upd.force_update);

    // Helper for raw TLS HTTP/1.1 calls against the real gateway.
    async fn raw_tls_get(addr: std::net::SocketAddr, policy: &TlsVerificationPolicy, path: &str, headers: &[(&str, &str)]) -> (String, String) {
        let tls_cfg = build_client_tls_config(policy, &[ALPN_HTTP11]).unwrap();
        let connector = TlsConnector::from(Arc::new(tls_cfg));
        let tcp = TcpStream::connect(addr).await.unwrap();
        let sn = ServerName::try_from("127.0.0.1".to_string()).unwrap();
        let mut tls = connector.connect(sn, tcp).await.unwrap();
        let mut req = format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n");
        for (k, v) in headers {
            req.push_str(&format!("{k}: {v}\r\n"));
        }
        req.push_str("\r\n");
        tls.write_all(req.as_bytes()).await.unwrap();
        tls.flush().await.unwrap();
        let mut buf = Vec::new();
        tls.read_to_end(&mut buf).await.unwrap();
        let full = String::from_utf8_lossy(&buf).into_owned();
        let (head, body) = full.split_once("\r\n\r\n").unwrap_or((&full, ""));
        (head.to_string(), body.to_string())
    }

    // 2. Forged TLS channel-binding signature over real TLS 1.3 -> 401 CHANNEL_BINDING_FAILED.
    let ts = now_unix_ms().to_string();
    let nonce = random_nonce_hex(16);
    let sess = EnvelopeSession::initiate(&gw.api_enc_pubkey, &ts, &nonce).unwrap();
    let tag = sess
        .seal_empty_request_tag("GET", "/api/v1/updates/check", &ts, &nonce, "SN-P1-FORGE")
        .unwrap();
    let epk_hex = sess.client_epk_hex();
    let bad_cb = "00".repeat(32);
    let (head, body) = raw_tls_get(
        gw.local_addr,
        &policy,
        "/api/v1/updates/check",
        &[
            (HEADER_TIMESTAMP, &ts),
            (HEADER_NONCE, &nonce),
            (HEADER_CLIENT_FP, "SN-P1-FORGE"),
            (HEADER_ENVELOPE_ALG, ENVELOPE_ALG_V1),
            (HEADER_ENVELOPE_EPK, &epk_hex),
            (HEADER_ENVELOPE_AAD_TAG, &tag),
            (HEADER_CB_SIG, &bad_cb),
        ],
    )
    .await;
    assert!(head.contains("401"), "expected 401, got {head}");
    assert!(body.contains("CHANNEL_BINDING_FAILED"), "got body: {body}");

    // 3. Replaying the exact same (timestamp, nonce) -> 401 NONCE_REPLAYED.
    let (head, body) = raw_tls_get(
        gw.local_addr,
        &policy,
        "/api/v1/updates/check",
        &[
            (HEADER_TIMESTAMP, &ts),
            (HEADER_NONCE, &nonce),
            (HEADER_CLIENT_FP, "SN-P1-FORGE"),
            (HEADER_ENVELOPE_ALG, ENVELOPE_ALG_V1),
            (HEADER_ENVELOPE_EPK, &epk_hex),
            (HEADER_ENVELOPE_AAD_TAG, &tag),
            (HEADER_CB_SIG, &bad_cb),
        ],
    )
    .await;
    assert!(head.contains("401"), "expected 401, got {head}");
    assert!(body.contains("NONCE_REPLAYED"), "got body: {body}");

    // 4. Tampered AAD (`x-stannum-fp` mismatch) with valid TLS CB -> 401 ENVELOPE_AUTH_FAILED.
    let ts2 = now_unix_ms().to_string();
    let nonce2 = random_nonce_hex(16);
    let sess2 = EnvelopeSession::initiate(&gw.api_enc_pubkey, &ts2, &nonce2).unwrap();
    let tag2 = sess2
        .seal_empty_request_tag("GET", "/api/v1/updates/check", &ts2, &nonce2, "SN-ORIG")
        .unwrap();
    let epk2 = sess2.client_epk_hex();
    let tls_cfg = build_client_tls_config(&policy, &[ALPN_HTTP11]).unwrap();
    let connector = TlsConnector::from(Arc::new(tls_cfg));
    let tcp = TcpStream::connect(gw.local_addr).await.unwrap();
    let sn = ServerName::try_from("127.0.0.1".to_string()).unwrap();
    let mut tls = connector.connect(sn, tcp).await.unwrap();
    let mut cb = [0u8; 32];
    tls.get_ref()
        .1
        .export_keying_material(
            &mut cb,
            &api_channel_binding_label(),
            Some(&api_channel_binding_context()),
        )
        .unwrap();
    let valid_cb_sig = compute_api_cb_sig(&cb, "GET", "/api/v1/updates/check", &ts2, &nonce2, b"");
    let req = format!(
        "GET /api/v1/updates/check HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\
         {HEADER_TIMESTAMP}: {ts2}\r\n{HEADER_NONCE}: {nonce2}\r\n\
         {HEADER_CLIENT_FP}: SN-TAMPERED\r\n{HEADER_ENVELOPE_ALG}: {ENVELOPE_ALG_V1}\r\n\
         {HEADER_ENVELOPE_EPK}: {epk2}\r\n{HEADER_ENVELOPE_AAD_TAG}: {tag2}\r\n\
         {HEADER_CB_SIG}: {valid_cb_sig}\r\n\r\n"
    );
    tls.write_all(req.as_bytes()).await.unwrap();
    tls.flush().await.unwrap();
    let mut resp_buf = Vec::new();
    tls.read_to_end(&mut resp_buf).await.unwrap();
    let resp_str = String::from_utf8_lossy(&resp_buf);
    assert!(resp_str.contains("401"), "expected 401, got {resp_str}");
    assert!(resp_str.contains("ENVELOPE_AUTH_FAILED"), "got {resp_str}");

    gw.shutdown().await;
}

#[tokio::test]
async fn http_auth_lifecycle_register_login_refresh_password_logout() {
    let gw = common::start_test_gateway(common::test_server_config()).await;
    let router = common::app_router(&gw);
    let pk = &gw.api_enc_pubkey;

    // Health, readiness, OpenAPI, and `/api/hi`
    let (s, hi) = common::json_request(&router, pk, Method::GET, "/api/hi", None, None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(hi["status"], "success");
    assert_eq!(hi["code"], 200);
    assert!(hi["timestamp"].as_u64().unwrap() > 1_000_000_000_000);
    assert_eq!(hi["data"]["service"], STANNUM_SERVER_SERVICE);
    let (s, hz) = common::json_request(&router, pk, Method::GET, "/healthz", None, None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(hz["status"], "success");
    assert_eq!(hz["data"]["status"], "ok");
    assert_eq!(
        common::json_request(&router, pk, Method::GET, "/readyz", None, None)
            .await
            .0,
        StatusCode::OK
    );
    let (s, oapi) =
        common::json_request(&router, pk, Method::GET, "/openapi.json", None, None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(oapi["openapi"], "3.1.0");

    // Generate a real license first, then register -> login -> profile (all encrypted under P1 envelope!)
    let super_tok = common::login_as(&router, pk, "HuMoLix", "123456").await;
    let (s, gen) = common::json_request(
        &router,
        pk,
        Method::POST,
        "/api/v1/admin/licenses",
        Some(&super_tok),
        Some(json!({
            "count": 1,
            "durationDays": 30,
            "quotaGb": 50
        })),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "license generation failed: {gen}");
    let real_code = gen["data"][0]["code"].as_str().unwrap().to_string();

    let (s, reg) = common::json_request(
        &router,
        pk,
        Method::POST,
        "/api/v1/auth/register",
        None,
        Some(json!({
            "username": "alice",
            "password": "Password1",
            "activationCode": real_code
        })),
    )
    .await;
    assert_eq!(s, StatusCode::CREATED, "register failed: {reg}");
    assert_eq!(reg["status"], "success");
    assert_eq!(reg["code"], 201);
    assert!(reg["timestamp"].as_u64().unwrap() > 1_000_000_000_000);

    let (s, login) = common::json_request(
        &router,
        pk,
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
        common::json_request(&router, pk, Method::GET, "/api/v1/profile", Some(&access), None)
            .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(profile["data"]["username"], "alice");

    // Change password
    let (s, _) = common::json_request(
        &router,
        pk,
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
        pk,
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
        pk,
        Method::POST,
        "/api/v1/auth/logout",
        Some(&new_access),
        Some(json!({})),
    )
    .await;
    assert_eq!(s, StatusCode::OK);

    let (s, _) = common::json_request(
        &router,
        pk,
        Method::GET,
        "/api/v1/profile",
        Some(&new_access),
        None,
    )
    .await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);

    gw.shutdown().await;
}

#[tokio::test]
async fn e2e_h2_alpn_multiplexes_real_http2_preface_and_tunnel() {
    let gw = common::start_test_gateway(common::test_server_config()).await;
    let policy = TlsVerificationPolicy::pinned_cert(gw.cert_sha256);

    let tls_cfg = build_client_tls_config(&policy, &[ALPN_H2]).unwrap();
    let connector = TlsConnector::from(Arc::new(tls_cfg));
    let tcp = TcpStream::connect(gw.local_addr).await.unwrap();
    let server_name = ServerName::try_from("127.0.0.1".to_string()).unwrap();
    let mut tls = connector.connect(server_name, tcp).await.unwrap();
    assert_eq!(tls.get_ref().1.alpn_protocol(), Some(ALPN_H2));

    tls.write_all(HTTP2_CLIENT_PREFACE).await.unwrap();
    tls.write_all(&[0, 0, 0, 0x04, 0x00, 0, 0, 0, 0])
        .await
        .unwrap();
    tls.flush().await.unwrap();

    let mut frame_hdr = [0u8; 9];
    tokio::time::timeout(
        std::time::Duration::from_secs(3),
        tls.read_exact(&mut frame_hdr),
    )
    .await
    .expect("server must respond with HTTP/2 SETTINGS frame")
    .expect("reading HTTP/2 SETTINGS frame failed");
    assert_eq!(frame_hdr[3], 0x04);

    let dial = TunnelDialConfig {
        server: gw.local_addr.to_string(),
        username: "HuMoLix".to_string(),
        pw_key: derive_password_key("HuMoLix", "123456"),
        machine_id: "SN-TEST-H2-MUX".to_string(),
        requested_mtu: 1420,
        enable_padding: true,
        tls_policy: policy,
        allow_tcp_fallback: true,
        configure_routes: false,
        engine: stannum_core::tunnel::TunnelEngine::Stp1,
    };
    assert!(authenticate_remote(&dial).await.unwrap().ok);

    gw.shutdown().await;
}

#[tokio::test]
async fn e2e_api_hi_requires_headers_and_returns_clock_skew() {
    let gw = common::start_test_gateway(ServerConfig::default()).await;
    let router = common::app_router(&gw);

    let (s, body) = common::raw_json_request(&router, Method::GET, "/api/hi", &[], None).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    assert_eq!(body["status"], "error");
    assert_eq!(body["code"], 400);
    assert_eq!(body["errorCode"], "MISSING_CLIENT_HEADERS");

    let stale_ts = now_unix_ms().saturating_sub(900_000).to_string();
    let nonce = random_nonce_hex(16);
    let proto = PROTOCOL_VERSION.to_string();
    let (s, body) = common::raw_json_request(
        &router,
        Method::GET,
        "/api/hi",
        &[
            (HEADER_CLIENT_FP, "SN-VM-DRIFT"),
            (HEADER_CLIENT_VERSION, &gw.state.config.latest_client_version),
            (HEADER_PROTOCOL_VERSION, &proto),
            (HEADER_TIMESTAMP, &stale_ts),
            (HEADER_NONCE, &nonce),
        ],
        None,
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(body["status"], "success");
    assert_eq!(body["code"], 200);
    assert!(body["data"]["clockSkewMs"].as_i64().unwrap() >= 890_000);

    gw.shutdown().await;
}

#[tokio::test]
async fn e2e_api_v1_enforces_timestamp_envelope_and_force_update_check() {
    let mut cfg = ServerConfig::default();
    cfg.min_client_version = "v202612010000a".to_string();
    cfg.latest_client_version = "v209912312359z".to_string();
    cfg.force_update_below_latest = true;
    let gw = common::start_test_gateway(cfg).await;
    let router = common::app_router(&gw);

    // Missing timestamp -> 400
    let (s, body) =
        common::raw_json_request(&router, Method::GET, "/api/v1/updates/check", &[], None).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    assert_eq!(body["errorCode"], "INVALID_TIMESTAMP");

    // Expired timestamp -> 401
    let expired = now_unix_ms().saturating_sub(600_000).to_string();
    let (s, body) = common::raw_json_request(
        &router,
        Method::GET,
        "/api/v1/updates/check",
        &[(HEADER_TIMESTAMP, &expired)],
        None,
    )
    .await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    assert_eq!(body["errorCode"], "TIMESTAMP_EXPIRED");
    assert!(body["data"]["serverTimeMs"].as_u64().unwrap() > 1_000_000_000_000);

    // Plaintext `/api/v1/*` request without `x-stannum-enc` -> 400 ENVELOPE_REQUIRED
    let now_ts = now_unix_ms().to_string();
    let nonce_plain = random_nonce_hex(16);
    let (s, body) = common::raw_json_request(
        &router,
        Method::GET,
        "/api/v1/updates/check",
        &[
            (HEADER_TIMESTAMP, &now_ts),
            (HEADER_NONCE, &nonce_plain),
            (HEADER_CLIENT_FP, "SN-PLAIN"),
        ],
        None,
    )
    .await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    assert_eq!(body["errorCode"], "ENVELOPE_REQUIRED");

    // Encrypted update check with protocol mismatch -> forceUpdate=true, protocol_mismatch
    let nonce1 = random_nonce_hex(16);
    let sess1 = EnvelopeSession::initiate(&gw.api_enc_pubkey, &now_ts, &nonce1).unwrap();
    let tag1 = sess1
        .seal_empty_request_tag("GET", "/api/v1/updates/check", &now_ts, &nonce1, "SN-FP-1")
        .unwrap();
    let req1 = axum::http::Request::builder()
        .method(Method::GET)
        .uri("/api/v1/updates/check")
        .header(HEADER_TIMESTAMP, &now_ts)
        .header(HEADER_NONCE, &nonce1)
        .header(HEADER_CLIENT_FP, "SN-FP-1")
        .header(HEADER_CLIENT_VERSION, "v209912312359z")
        .header(HEADER_PROTOCOL_VERSION, "99")
        .header(HEADER_ENVELOPE_ALG, ENVELOPE_ALG_V1)
        .header(HEADER_ENVELOPE_EPK, sess1.client_epk_hex())
        .header(HEADER_ENVELOPE_AAD_TAG, tag1)
        .body(axum::body::Body::empty())
        .unwrap();
    let resp1 = tower::ServiceExt::oneshot(router.clone(), req1).await.unwrap();
    assert_eq!(resp1.status(), StatusCode::OK);
    let enc1 = axum::body::to_bytes(resp1.into_body(), 1024 * 1024).await.unwrap();
    let dec1 = sess1
        .open_response("GET", "/api/v1/updates/check", 200, &now_ts, &nonce1, &enc1)
        .unwrap();
    let v1: serde_json::Value = serde_json::from_slice(&dec1).unwrap();
    assert_eq!(v1["data"]["forceUpdate"], true);
    assert_eq!(v1["data"]["forceUpdateReason"], "protocol_mismatch");

    // Encrypted update check with valid protocol but below latest -> policy_required
    let (s, v2) = common::json_request(
        &router,
        &gw.api_enc_pubkey,
        Method::GET,
        "/api/v1/updates/check",
        None,
        None,
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(v2["data"]["forceUpdate"], true);
    assert_eq!(v2["data"]["forceUpdateReason"], "policy_required");

    gw.shutdown().await;
}

#[tokio::test]
async fn e2e_update_version_and_download_endpoint() {
    let tmp_dir = std::env::temp_dir().join(format!(
        "stannum-pkg-test-{}",
        now_unix_ms()
    ));
    std::fs::create_dir_all(&tmp_dir).unwrap();
    let payload = b"MZ-stannum-test-installer-bytes".to_vec();
    let expected_sha = stannum_protocol::cert_sha256_hex(&payload);
    let version = "v202701011200a";
    let filename = format!("stannum-client-win-amd64-{version}.exe");
    std::fs::write(tmp_dir.join(&filename), &payload).unwrap();
    let manifest = json!({
        "version": version,
        "filename": filename,
        "sha256": expected_sha,
        "size": payload.len(),
    });
    std::fs::write(tmp_dir.join("latest-win-amd64.json"), manifest.to_string()).unwrap();

    let mut cfg = ServerConfig::default();
    cfg.required_client_version = version.to_string();
    cfg.latest_client_version = version.to_string();
    cfg.client_packages_dir = tmp_dir.clone();
    let gw = common::start_test_gateway(cfg).await;
    let router = common::app_router(&gw);

    let (s, ver_body) = common::raw_json_request(
        &router,
        Method::GET,
        "/api/update/version",
        &[],
        None,
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(ver_body["status"], "success");
    assert_eq!(ver_body["data"]["requiredClientVersion"], version);
    assert_eq!(ver_body["data"]["downloadAvailable"], true);
    assert_eq!(ver_body["data"]["sha256"], expected_sha);
    assert_eq!(ver_body["data"]["fileSize"], payload.len());

    // Valid latest download streams bytes with matching SHA-256 and version headers.
    let req_ok = axum::http::Request::builder()
        .method(Method::GET)
        .uri("/api/update/download?platform=win&arch=amd64&version=latest")
        .body(axum::body::Body::empty())
        .unwrap();
    let resp_ok = tower::ServiceExt::oneshot(router.clone(), req_ok).await.unwrap();
    assert_eq!(resp_ok.status(), StatusCode::OK);
    assert_eq!(
        resp_ok
            .headers()
            .get("x-stannum-sha256")
            .and_then(|v| v.to_str().ok()),
        Some(expected_sha.as_str())
    );
    assert_eq!(
        resp_ok
            .headers()
            .get("x-stannum-package-version")
            .and_then(|v| v.to_str().ok()),
        Some(version)
    );
    let body_bytes = axum::body::to_bytes(resp_ok.into_body(), 1024 * 1024)
        .await
        .unwrap();
    assert_eq!(body_bytes.as_ref(), payload.as_slice());

    // Path traversal rejected with 400.
    let (s_bad, bad_body) = common::raw_json_request(
        &router,
        Method::GET,
        "/api/update/download?platform=win&arch=amd64&version=../secret",
        &[],
        None,
    )
    .await;
    assert_eq!(s_bad, StatusCode::BAD_REQUEST);
    assert_eq!(bad_body["errorCode"], "INVALID_DOWNLOAD_PARAMS");

    // Missing version returns 404.
    let (s_missing, miss_body) = common::raw_json_request(
        &router,
        Method::GET,
        "/api/update/download?platform=win&arch=amd64&version=v199901010000a",
        &[],
        None,
    )
    .await;
    assert_eq!(s_missing, StatusCode::NOT_FOUND);
    assert_eq!(miss_body["errorCode"], "PACKAGE_NOT_FOUND");

    gw.shutdown().await;
    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[tokio::test]
async fn banned_user_login_returns_user_banned_code_and_exact_message() {
    let gw = common::start_test_gateway(common::test_server_config()).await;
    let router = common::app_router(&gw);
    let pk = &gw.api_enc_pubkey;

    let (status, body) = common::json_request(
        &router,
        pk,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({
            "username": "zhangsan",
            "password": "123456",
            "machineId": "SN-TEST-BANNED",
        })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(body["errorCode"], "USER_BANNED");
    assert_eq!(
        body["message"],
        "该用户已经在该服务器上被封禁，请联系管理员"
    );

    let dial = TunnelDialConfig {
        server: gw.local_addr.to_string(),
        username: "zhangsan".to_string(),
        pw_key: derive_password_key("zhangsan", "123456"),
        machine_id: "SN-TEST-BANNED".to_string(),
        requested_mtu: 1420,
        enable_padding: true,
        tls_policy: TlsVerificationPolicy::pinned_cert(gw.cert_sha256),
        allow_tcp_fallback: true,
        configure_routes: false,
        engine: stannum_core::tunnel::TunnelEngine::Stp1,
    };
    let err = authenticate_remote(&dial)
        .await
        .expect_err("banned user must be rejected by tunnel auth");
    assert_eq!(err, "该用户已经在该服务器上被封禁，请联系管理员");

    gw.shutdown().await;
}

#[tokio::test]
async fn register_rejects_unissued_license_code() {
    let gw = common::start_test_gateway(common::test_server_config()).await;
    let router = common::app_router(&gw);

    let (status, body) = common::json_request(
        &router,
        &gw.api_enc_pubkey,
        Method::POST,
        "/api/v1/auth/register",
        None,
        Some(json!({
            "username": "ghost",
            "password": "Password1",
            "activationCode": "KEY-FAKE-1234-5678",
        })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "unissued license must fail: {body}");

    gw.shutdown().await;
}

#[tokio::test]
async fn sqlite_persistence_survives_restart_with_zero_mock_data() {
    let tmp_dir = std::env::temp_dir().join(format!("stannum-sqlite-test-{}", now_unix_ms()));
    std::fs::create_dir_all(&tmp_dir).unwrap();
    let db_path = tmp_dir.join("stannum.db");

    let make_cfg = || {
        let mut cfg = ServerConfig::default();
        cfg.listen_addr = "127.0.0.1:0".parse().unwrap();
        cfg.skip_init_check = true;
        cfg.rate_limit_rpm = 10_000;
        cfg.database_path = Some(db_path.clone());
        cfg.init_admin_username = Some("rootadmin".to_string());
        cfg.init_admin_password = Some("InitStrongPass1".to_string());
        cfg
    };

    // First boot on empty SQLite file: only 1 bootstrapped super-admin, 0 licenses, 0 audit logs.
    let gw1 = stannum_api::RunningApiGateway::start(make_cfg())
        .await
        .expect("first gateway boot should succeed");
    let r1 = common::app_router(&gw1);
    let tok1 = common::login_as(&r1, &gw1.api_enc_pubkey, "rootadmin", "InitStrongPass1").await;

    let (s, users) = common::json_request(&r1, &gw1.api_enc_pubkey, Method::GET, "/api/v1/admin/users", Some(&tok1), None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(users["data"].as_array().unwrap().len(), 1);
    assert_eq!(users["data"][0]["username"], "rootadmin");
    assert_eq!(users["data"][0]["role"], "超级管理员");

    let (s, lics) = common::json_request(&r1, &gw1.api_enc_pubkey, Method::GET, "/api/v1/admin/licenses", Some(&tok1), None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(lics["data"].as_array().unwrap().len(), 0);

    let (s, logs) = common::json_request(&r1, &gw1.api_enc_pubkey, Method::GET, "/api/v1/admin/audit-logs", Some(&tok1), None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(logs["data"].as_array().unwrap().len(), 0);

    // Create a license, register a user, and logout (revoke token).
    let (s, gen) = common::json_request(
        &r1,
        &gw1.api_enc_pubkey,
        Method::POST,
        "/api/v1/admin/licenses",
        Some(&tok1),
        Some(json!({
            "count": 1,
            "durationDays": 30,
            "quotaGb": 100
        })),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    let code = gen["data"][0]["code"].as_str().unwrap().to_string();

    let (s, _) = common::json_request(
        &r1,
        &gw1.api_enc_pubkey,
        Method::POST,
        "/api/v1/auth/register",
        None,
        Some(json!({
            "username": "bob",
            "password": "Password1",
            "activationCode": code
        })),
    )
    .await;
    assert_eq!(s, StatusCode::CREATED);

    let (s, _) = common::json_request(
        &r1,
        &gw1.api_enc_pubkey,
        Method::POST,
        "/api/v1/auth/logout",
        Some(&tok1),
        Some(json!({})),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    gw1.shutdown().await;

    // Second boot on the exact same SQLite file: user, license, audit logs, and revoked token persist.
    let gw2 = stannum_api::RunningApiGateway::start(make_cfg())
        .await
        .expect("second gateway boot should succeed");
    let r2 = common::app_router(&gw2);

    // Old logged-out token must still be rejected after restart!
    let (s, _) = common::json_request(&r2, &gw2.api_enc_pubkey, Method::GET, "/api/v1/profile", Some(&tok1), None).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);

    let tok2 = common::login_as(&r2, &gw2.api_enc_pubkey, "rootadmin", "InitStrongPass1").await;
    let (s, users2) = common::json_request(&r2, &gw2.api_enc_pubkey, Method::GET, "/api/v1/admin/users", Some(&tok2), None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(users2["data"].as_array().unwrap().len(), 2);

    let (s, lics2) = common::json_request(&r2, &gw2.api_enc_pubkey, Method::GET, "/api/v1/admin/licenses", Some(&tok2), None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(lics2["data"].as_array().unwrap().len(), 1);
    assert_eq!(lics2["data"][0]["status"], "used");
    assert_eq!(lics2["data"][0]["usedBy"], "bob");

    let (s, logs2) = common::json_request(&r2, &gw2.api_enc_pubkey, Method::GET, "/api/v1/admin/audit-logs", Some(&tok2), None).await;
    assert_eq!(s, StatusCode::OK);
    assert!(logs2["data"].as_array().unwrap().len() >= 2);

    let (s, metrics) = common::json_request(&r2, &gw2.api_enc_pubkey, Method::GET, "/api/v1/admin/gateways/metrics", Some(&tok2), None).await;
    assert_eq!(s, StatusCode::OK);
    assert!(metrics["data"]["memoryTotalMb"].as_u64().unwrap() > 0);
    assert!(metrics["data"]["cpuUsagePct"].as_f64().is_some());

    gw2.shutdown().await;
    let _ = std::fs::remove_dir_all(&tmp_dir);
}
