use axum::extract::{Request, State};
use axum::http::header::AUTHORIZATION;
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use stannum_domain::TokenClaims;

use crate::error::ApiError;
use crate::state::ApiState;

pub fn extract_bearer(req: &Request) -> Option<String> {
    let raw = req.headers().get(AUTHORIZATION)?.to_str().ok()?;
    let token = raw.strip_prefix("Bearer ")?.trim();
    if token.is_empty() {
        None
    } else {
        Some(token.to_string())
    }
}

pub async fn require_auth(
    State(state): State<ApiState>,
    mut req: Request,
    next: Next,
) -> Response {
    let Some(token) = extract_bearer(&req) else {
        return ApiError::unauthorized("缺少访问令牌").into_response();
    };
    let claims: TokenClaims = match state.services.auth.verify_access_token(&token).await {
        Ok(c) => c,
        Err(err) => return ApiError::from(err).into_response(),
    };
    req.extensions_mut().insert(claims);
    next.run(req).await
}
