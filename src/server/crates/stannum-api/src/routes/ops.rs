use axum::extract::State;
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::json;
use stannum_protocol::{ServerHiResponse, STANNUM_SERVER_SERVICE};

use crate::openapi;
use crate::state::ApiState;

/// Raw `/api/hi` discovery endpoint consumed by `stannum_core::tunnel::probe_server_hi`
/// before sending any login credentials.
pub async fn api_hi(State(state): State<ApiState>) -> Response {
    let info = state.services.release.server_hi();
    let payload = ServerHiResponse {
        service: info.service,
        protocol: info.protocol,
        protocol_version: info.protocol_version,
        server_version: info.server_version,
        min_client_version: info.min_client_version,
        latest_client_version: info.latest_client_version,
        transports: info.transports,
        server_name: info.server_name,
        server_time_unix: info.server_time_unix,
    };
    let mut resp = (StatusCode::OK, Json(payload)).into_response();
    resp.headers_mut().insert(
        header::HeaderName::from_static("x-stannum-server"),
        HeaderValue::from_static(STANNUM_SERVER_SERVICE),
    );
    resp
}

pub async fn healthz() -> impl IntoResponse {
    (StatusCode::OK, Json(json!({ "status": "ok" })))
}

pub async fn readyz(State(state): State<ApiState>) -> impl IntoResponse {
    let metrics = state
        .services
        .gateways
        .system_metrics(&state.config.listen_addr.to_string())
        .await
        .ok();
    let mut body = json!({
        "status": "ready",
        "service": STANNUM_SERVER_SERVICE,
        "serverVersion": state.config.server_version,
        "onlineTunnels": metrics.as_ref().map(|m| m.online_tunnels).unwrap_or(0),
    });
    if let Some(report) = &state.init_report {
        body["init"] = json!({
            "platform": report.platform.pretty_name,
            "overall": report.overall.as_str(),
            "ipForwardEnabled": report.env.sysctl.ip_forward_enabled,
            "warnings": report.warning_count(),
            "errors": report.error_count(),
        });
    }
    (StatusCode::OK, Json(body))
}

pub async fn openapi_json() -> impl IntoResponse {
    Json(openapi::build_spec())
}
