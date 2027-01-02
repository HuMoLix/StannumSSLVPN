pub mod ops;
pub mod v1;

use axum::routing::get;
use axum::Router;
use tower_http::cors::CorsLayer;

use crate::middleware::rate_limit::rate_limit_layer;
use crate::middleware::request_id::request_id_layer;
use crate::middleware::security_headers::security_headers_layer;
use crate::state::ApiState;

pub fn build_router(state: ApiState) -> Router {
    Router::new()
        .route("/api/hi", get(ops::api_hi))
        .route("/api/update/version", get(ops::api_update_version))
        .route("/api/update/download", get(ops::api_update_download))
        .route("/healthz", get(ops::healthz))
        .route("/readyz", get(ops::readyz))
        .route("/openapi.json", get(ops::openapi_json))
        .nest("/api/v1", v1::router(state.clone()))
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            rate_limit_layer,
        ))
        .layer(axum::middleware::from_fn(security_headers_layer))
        .layer(axum::middleware::from_fn(request_id_layer))
        .layer(CorsLayer::permissive())
        .with_state(state)
}
