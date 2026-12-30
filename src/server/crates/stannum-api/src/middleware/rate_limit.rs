use std::net::SocketAddr;

use axum::extract::{ConnectInfo, Request, State};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

use crate::error::ApiError;
use crate::state::ApiState;

pub async fn rate_limit_layer(
    State(state): State<ApiState>,
    req: Request,
    next: Next,
) -> Response {
    let key = req
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|ci| ci.0.ip().to_string())
        .unwrap_or_else(|| "local".to_string());

    if let Err(err) = state.services.rate_limiter.check(&key).await {
        return ApiError::from(err).into_response();
    }
    next.run(req).await
}
