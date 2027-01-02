use axum::body::{to_bytes, Body};
use axum::http::{header, Method, Request, StatusCode};
use axum::Router;
use serde_json::{json, Value};
use stannum_api::{build_router, RunningApiGateway};
use stannum_domain::GIB;
use stannum_infra::{SeedUserConfig, ServerConfig};
use stannum_protocol::{
    now_unix_ms, random_nonce_hex, EnvelopeSession, ENVELOPE_ALG_V1, HEADER_CLIENT_FP,
    HEADER_CLIENT_VERSION, HEADER_ENVELOPE_AAD_TAG, HEADER_ENVELOPE_ALG, HEADER_ENVELOPE_EPK,
    HEADER_NONCE, HEADER_PROTOCOL_VERSION, HEADER_TIMESTAMP, PROTOCOL_VERSION,
};
use tower::ServiceExt;

#[allow(dead_code)]
pub fn test_server_config() -> ServerConfig {
    let mut cfg = ServerConfig::default();
    cfg.users = vec![
        SeedUserConfig {
            username: "HuMoLix".to_string(),
            password: "123456".to_string(),
            role: "超级管理员".to_string(),
            unlimited: true,
            quota_bytes: stannum_domain::SUPER_ADMIN_TRAFFIC_BYTES as u64,
            days_remaining: stannum_domain::UNLIMITED_DURATION_DAYS,
            expires_at: "永久有效".to_string(),
            speed_limit_mbps: None,
            banned: false,
            max_device_count: 0,
            unbind_quota: 10,
        },
        SeedUserConfig {
            username: "admin".to_string(),
            password: "123456".to_string(),
            role: "管理员".to_string(),
            unlimited: true,
            quota_bytes: stannum_domain::LICENSE_UNLIMITED_TRAFFIC_BYTES as u64,
            days_remaining: stannum_domain::UNLIMITED_DURATION_DAYS,
            expires_at: "永久有效".to_string(),
            speed_limit_mbps: None,
            banned: false,
            max_device_count: 5,
            unbind_quota: 10,
        },
        SeedUserConfig {
            username: "vip".to_string(),
            password: "123456".to_string(),
            role: "VIP".to_string(),
            unlimited: false,
            quota_bytes: (200 * GIB) as u64,
            days_remaining: 120,
            expires_at: "2027-04-28 23:59".to_string(),
            speed_limit_mbps: None,
            banned: false,
            max_device_count: 3,
            unbind_quota: 10,
        },
        SeedUserConfig {
            username: "demo".to_string(),
            password: "123456".to_string(),
            role: "普通用户".to_string(),
            unlimited: false,
            quota_bytes: (14 * GIB) as u64,
            days_remaining: 5,
            expires_at: "2027-01-03 18:00".to_string(),
            speed_limit_mbps: Some(50),
            banned: false,
            max_device_count: 1,
            unbind_quota: 1,
        },
        SeedUserConfig {
            username: "zhangsan".to_string(),
            password: "123456".to_string(),
            role: "封禁".to_string(),
            unlimited: false,
            quota_bytes: 0,
            days_remaining: 0,
            expires_at: "2026-12-20 12:00".to_string(),
            speed_limit_mbps: None,
            banned: true,
            max_device_count: 1,
            unbind_quota: 1,
        },
    ];
    cfg
}

#[allow(dead_code)]
pub async fn start_test_gateway(mut cfg: ServerConfig) -> RunningApiGateway {
    cfg.listen_addr = "127.0.0.1:0".parse().unwrap();
    cfg.api_listen_addr = None;
    cfg.tun_enabled = false;
    cfg.skip_init_check = true;
    cfg.database_path = None;
    cfg.rate_limit_rpm = 10_000;
    RunningApiGateway::start(cfg)
        .await
        .expect("test API gateway should start")
}

pub fn app_router(gw: &RunningApiGateway) -> Router {
    build_router(gw.state.clone())
}

#[allow(dead_code)]
pub async fn raw_json_request(
    router: &Router,
    method: Method,
    uri: &str,
    headers: &[(&str, &str)],
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    for (k, v) in headers {
        builder = builder.header(*k, *v);
    }
    let req = match body {
        Some(val) => builder
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(val.to_string()))
            .unwrap(),
        None => builder.body(Body::empty()).unwrap(),
    };
    let resp = router.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = to_bytes(resp.into_body(), 1024 * 1024).await.unwrap();
    let parsed: Value = serde_json::from_slice(&bytes).unwrap_or(json!({}));
    (status, parsed)
}

#[allow(dead_code)]
pub async fn json_request(
    router: &Router,
    server_enc_pk: &[u8; 32],
    method: Method,
    uri: &str,
    bearer: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let ts = now_unix_ms().to_string();
    let nonce = random_nonce_hex(16);
    let proto = PROTOCOL_VERSION.to_string();
    let fp = "SN-TEST-FP";

    let client_ver = ServerConfig::default().latest_client_version;
    let mut builder = Request::builder()
        .method(method.clone())
        .uri(uri)
        .header(HEADER_TIMESTAMP, &ts)
        .header(HEADER_NONCE, &nonce)
        .header(HEADER_CLIENT_FP, fp)
        .header(HEADER_CLIENT_VERSION, &client_ver)
        .header(HEADER_PROTOCOL_VERSION, &proto);
    if let Some(tok) = bearer {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {tok}"));
    }

    if uri.starts_with("/api/v1/") {
        let session = EnvelopeSession::initiate(server_enc_pk, &ts, &nonce).unwrap();
        builder = builder
            .header(HEADER_ENVELOPE_ALG, ENVELOPE_ALG_V1)
            .header(HEADER_ENVELOPE_EPK, session.client_epk_hex());
        let plain = body.map(|v| serde_json::to_vec(&v).unwrap()).unwrap_or_default();
        let req = if plain.is_empty() {
            let tag = session
                .seal_empty_request_tag(method.as_str(), uri, &ts, &nonce, fp)
                .unwrap();
            builder
                .header(HEADER_ENVELOPE_AAD_TAG, tag)
                .body(Body::empty())
                .unwrap()
        } else {
            let sealed = session
                .seal_request(method.as_str(), uri, &ts, &nonce, fp, &plain)
                .unwrap();
            builder
                .header(header::CONTENT_TYPE, "application/octet-stream")
                .body(Body::from(sealed))
                .unwrap()
        };
        let resp = router.clone().oneshot(req).await.unwrap();
        let status = resp.status();
        let is_enc = resp
            .headers()
            .get(HEADER_ENVELOPE_ALG)
            .and_then(|v| v.to_str().ok())
            == Some(ENVELOPE_ALG_V1);
        let bytes = to_bytes(resp.into_body(), 1024 * 1024).await.unwrap();
        let decoded = if is_enc {
            session
                .open_response(method.as_str(), uri, status.as_u16(), &ts, &nonce, &bytes)
                .expect("encrypted test response must decrypt cleanly")
        } else {
            bytes.to_vec()
        };
        let parsed: Value = serde_json::from_slice(&decoded).unwrap_or(json!({}));
        return (status, parsed);
    }

    let req = match body {
        Some(val) => builder
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(val.to_string()))
            .unwrap(),
        None => builder.body(Body::empty()).unwrap(),
    };
    let resp = router.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = to_bytes(resp.into_body(), 1024 * 1024).await.unwrap();
    let parsed: Value = serde_json::from_slice(&bytes).unwrap_or(json!({}));
    (status, parsed)
}

#[allow(dead_code)]
pub async fn login_as(
    router: &Router,
    server_enc_pk: &[u8; 32],
    username: &str,
    password: &str,
) -> String {
    let (status, body) = json_request(
        router,
        server_enc_pk,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({
            "username": username,
            "password": password,
            "machineId": "SN-TEST-API",
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "login failed: {body}");
    body["data"]["accessToken"].as_str().unwrap().to_string()
}
