use axum::extract::State;
use axum::response::Response;
use axum::routing::post;
use axum::{Extension, Json, Router};
use stannum_domain::TokenClaims;

use crate::dto::auth::{
    ChangePasswordBody, LoginBody, LoginResponseDto, LogoutBody, RefreshBody, RegisterBody,
    UserSummaryDto,
};
use crate::error::ApiResult;
use crate::middleware::auth::require_auth;
use crate::response::ApiResponse;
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
    Json(body): Json<LoginBody>,
) -> ApiResult<Json<ApiResponse<LoginResponseDto>>> {
    let outcome = state
        .services
        .auth
        .login(
            &body.username,
            &body.password,
            body.machine_id.as_deref(),
            body.totp_code.as_deref(),
        )
        .await?;
    Ok(ApiResponse::ok(LoginResponseDto::from_outcome(
        outcome.tokens,
        &outcome.user,
    )))
}

async fn register(
    State(state): State<ApiState>,
    Json(body): Json<RegisterBody>,
) -> ApiResult<Response> {
    let user = state
        .services
        .auth
        .register(&body.username, &body.password, &body.activation_code)
        .await?;
    Ok(ApiResponse::created(UserSummaryDto::from(&user)))
}

async fn refresh(
    State(state): State<ApiState>,
    Json(body): Json<RefreshBody>,
) -> ApiResult<Json<ApiResponse<stannum_domain::TokenPair>>> {
    let pair = state.services.auth.refresh(&body.refresh_token).await?;
    Ok(ApiResponse::ok(pair))
}

async fn logout(
    State(state): State<ApiState>,
    Extension(claims): Extension<TokenClaims>,
    body: Option<Json<LogoutBody>>,
) -> ApiResult<Json<ApiResponse<serde_json::Value>>> {
    let rt = body.as_ref().and_then(|b| b.refresh_token.as_deref());
    state.services.auth.logout(&claims, rt).await?;
    Ok(ApiResponse::ok(serde_json::json!({ "loggedOut": true })))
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
    Ok(ApiResponse::ok(serde_json::json!({ "updated": true })))
}
