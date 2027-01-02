use std::net::SocketAddr;

use axum::extract::{ConnectInfo, State};
use axum::response::Response;
use axum::routing::post;
use axum::{Extension, Json, Router};
use stannum_domain::TokenClaims;

use crate::dto::auth::{
    login_response_from, user_summary_from, ChangePasswordBody, LoginBody, LoginResponseDto,
    LogoutBody, RefreshBody, RegisterBody,
};
use crate::error::ApiResult;
use crate::middleware::auth::require_auth;
use crate::response::{self, ApiResponse};
use crate::state::ApiState;

pub fn router(state: ApiState) -> Router<ApiState> {
    let protected = Router::new()
        .route("/logout", post(logout))
        .route("/password", post(change_password))
        .route_layer(axum::middleware::from_fn_with_state(state, require_auth));

    Router::new()
        .route("/login", post(login))
        .route("/register", post(register))
        .route("/refresh", post(refresh))
        .merge(protected)
}

async fn login(
    State(state): State<ApiState>,
    conn_info: Option<Extension<ConnectInfo<SocketAddr>>>,
    Json(body): Json<LoginBody>,
) -> ApiResult<Json<ApiResponse<LoginResponseDto>>> {
    let login_ip = conn_info.map(|Extension(ConnectInfo(addr))| addr.ip().to_string());
    let outcome = state
        .services
        .auth
        .login(
            &body.username,
            &body.password,
            body.machine_id.as_deref(),
            body.device_name.as_deref(),
            login_ip.as_deref(),
            body.totp_code.as_deref(),
        )
        .await?;
    Ok(response::ok(login_response_from(
        outcome.tokens,
        &outcome.user,
    )))
}

async fn register(
    State(state): State<ApiState>,
    conn_info: Option<Extension<ConnectInfo<SocketAddr>>>,
    Json(body): Json<RegisterBody>,
) -> ApiResult<Response> {
    let login_ip = conn_info.map(|Extension(ConnectInfo(addr))| addr.ip().to_string());
    let user = state
        .services
        .auth
        .register(
            &body.username,
            &body.password,
            &body.activation_code,
            body.device_hash.as_deref(),
            body.device_name.as_deref(),
            login_ip.as_deref(),
        )
        .await?;
    Ok(response::created(user_summary_from(&user)))
}

async fn refresh(
    State(state): State<ApiState>,
    Json(body): Json<RefreshBody>,
) -> ApiResult<Json<ApiResponse<stannum_domain::TokenPair>>> {
    let pair = state.services.auth.refresh(&body.refresh_token).await?;
    Ok(response::ok(pair))
}

async fn logout(
    State(state): State<ApiState>,
    Extension(claims): Extension<TokenClaims>,
    body: Option<Json<LogoutBody>>,
) -> ApiResult<Json<ApiResponse<serde_json::Value>>> {
    let rt = body.as_ref().and_then(|b| b.refresh_token.as_deref());
    state.services.auth.logout(&claims, rt).await?;
    Ok(response::ok(serde_json::json!({ "loggedOut": true })))
}

async fn change_password(
    State(state): State<ApiState>,
    Extension(claims): Extension<TokenClaims>,
    Json(body): Json<ChangePasswordBody>,
) -> ApiResult<Json<ApiResponse<serde_json::Value>>> {
    state
        .services
        .auth
        .change_password(
            &claims.sub,
            &body.current_password,
            &body.new_password,
            &body.confirm_password,
        )
        .await?;
    Ok(response::ok(serde_json::json!({ "updated": true })))
}
