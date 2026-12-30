use axum::extract::{Path, State};
use axum::routing::{get, post, put};
use axum::{Extension, Json, Router};
use stannum_app::EditUserCommand;
use stannum_domain::TokenClaims;

use crate::dto::admin::EditUserBody;
use crate::dto::auth::UserSummaryDto;
use crate::dto::session::KickResultDto;
use crate::error::ApiResult;
use crate::response::ApiResponse;
use crate::state::ApiState;

pub fn router() -> Router<ApiState> {
    Router::new()
        .route("/", get(list_users))
        .route("/{username}", put(edit_user))
        .route("/{username}/toggle-status", post(toggle_user_status))
        .route("/{username}/kick", post(kick_user))
}

async fn list_users(
    State(state): State<ApiState>,
) -> ApiResult<Json<ApiResponse<Vec<UserSummaryDto>>>> {
    let users = state.services.rbac.list_users().await?;
    Ok(ApiResponse::ok(users.iter().map(UserSummaryDto::from).collect()))
}

async fn edit_user(
    State(state): State<ApiState>,
    Extension(claims): Extension<TokenClaims>,
    Path(username): Path<String>,
    Json(body): Json<EditUserBody>,
) -> ApiResult<Json<ApiResponse<UserSummaryDto>>> {
    let updated = state
        .services
        .rbac
        .edit_user(
            &claims.sub,
            &claims.role,
            EditUserCommand {
                username,
                new_password: body.new_password,
                days_remaining: body.days_remaining,
                role: body.role,
            },
        )
        .await?;
    Ok(ApiResponse::ok(UserSummaryDto::from(&updated)))
}

async fn toggle_user_status(
    State(state): State<ApiState>,
    Extension(claims): Extension<TokenClaims>,
    Path(username): Path<String>,
) -> ApiResult<Json<ApiResponse<UserSummaryDto>>> {
    let updated = state
        .services
        .rbac
        .toggle_user_status(&claims.sub, &claims.role, &username)
        .await?;
    Ok(ApiResponse::ok(UserSummaryDto::from(&updated)))
}

async fn kick_user(
    State(state): State<ApiState>,
    Extension(claims): Extension<TokenClaims>,
    Path(username): Path<String>,
) -> ApiResult<Json<ApiResponse<KickResultDto>>> {
    let kicked = state
        .services
        .sessions
        .kick_user(&claims.sub, &claims.role, &username)
        .await?;
    Ok(ApiResponse::ok(KickResultDto {
        target: username,
        kicked,
    }))
}
