use axum::extract::{Query, State};
use axum::http::HeaderMap;
use axum::routing::get;
use axum::{Json, Router};
use stannum_domain::ClientVersionContext;
use stannum_protocol::{
    HEADER_CLIENT_FP, HEADER_CLIENT_VERSION, HEADER_PROTOCOL_VERSION, HEADER_TIMESTAMP,
};

use crate::dto::update::{update_check_from, UpdateCheckQuery, UpdateCheckResponse};
use crate::response::{self, ApiResponse};
use crate::state::ApiState;

pub fn router() -> Router<ApiState> {
    Router::new().route("/check", get(check_update))
}

fn read_header<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers
        .get(name)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

async fn check_update(
    State(state): State<ApiState>,
    headers: HeaderMap,
    Query(query): Query<UpdateCheckQuery>,
) -> Json<ApiResponse<UpdateCheckResponse>> {
    let client_version = read_header(&headers, HEADER_CLIENT_VERSION)
        .unwrap_or(&query.version)
        .to_string();
    let protocol_version = read_header(&headers, HEADER_PROTOCOL_VERSION)
        .and_then(|s| s.parse::<u8>().ok())
        .or(query.protocol_version);
    let fp = read_header(&headers, HEADER_CLIENT_FP)
        .unwrap_or("")
        .to_string();
    let timestamp_ms = read_header(&headers, HEADER_TIMESTAMP).and_then(|s| s.parse::<u64>().ok());

    let ctx = ClientVersionContext {
        fp,
        client_version,
        protocol_version,
        timestamp_ms,
    };
    let info = state.services.release.check_update(&ctx);
    response::ok(update_check_from(info))
}
