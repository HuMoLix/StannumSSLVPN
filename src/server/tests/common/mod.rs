use axum::body::{to_bytes, Body};
use axum::http::{header, Method, Request, StatusCode};
use axum::Router;
use serde_json::{json, Value};
use stannum_api::{build_router, RunningApiGateway};
use stannum_infra::ServerConfig;
use tower::ServiceExt;

#[allow(dead_code)]
pub async fn start_test_gateway(mut cfg: ServerConfig) -> RunningApiGateway {
    cfg.listen_addr = "127.0.0.1:0".parse().unwrap();
    cfg.api_listen_addr = None;
    cfg.tun_enabled = false;
    cfg.skip_init_check = true;
    cfg.data_file = None;
    cfg.rate_limit_rpm = 10_000;
    RunningApiGateway::start(cfg)
        .await
        .expect("test API gateway should start")
}

pub fn app_router(gw: &RunningApiGateway) -> Router {
    build_router(gw.state.clone())
}

pub async fn json_request(
    router: &Router,
    method: Method,
    uri: &str,
    bearer: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(tok) = bearer {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {tok}"));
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
pub async fn login_as(router: &Router, username: &str, password: &str) -> String {
    let (status, body) = json_request(
        router,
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
    assert_eq!(status, StatusCode::OK, "login failed for {username}: {body}");
    body["data"]["accessToken"]
        .as_str()
        .expect("missing accessToken")
        .to_string()
}
