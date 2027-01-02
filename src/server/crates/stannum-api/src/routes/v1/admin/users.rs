use axum::extract::{Path, State};
use axum::routing::{delete, get, post, put};
use axum::{Extension, Json, Router};
use stannum_app::EditUserCommand;
use stannum_domain::TokenClaims;

use crate::dto::admin::{
    EditUserBody, ResetUserBody, RevokeUserLicenseResultDto, UserDetailDto,
};
use crate::dto::auth::{user_summary_from, UserSummaryDto};
use crate::dto::session::KickResultDto;
use crate::error::ApiResult;
use crate::response::{self, ApiResponse};
use crate::state::ApiState;

pub fn router() -> Router<ApiState> {
    Router::new()
        .route("/", get(list_users))
        .route("/{username}", put(edit_user))
        .route("/{username}/detail", get(get_user_detail))
        .route("/{username}/toggle-status", post(toggle_user_status))
        .route("/{username}/kick", post(kick_user))
        .route("/{username}/reset", post(reset_user))
        .route("/{username}/licenses/{code}/revoke", post(revoke_user_license))
        .route(
            "/{username}/devices/{device_hash}/toggle-ban",
            post(toggle_device_ban),
        )
        .route(
            "/{username}/devices/{device_hash}",
            delete(remove_user_device),
        )
}

async fn list_users(
    State(state): State<ApiState>,
) -> ApiResult<Json<ApiResponse<Vec<UserSummaryDto>>>> {
    let users = state.services.rbac.list_users().await?;
    Ok(response::ok(users.iter().map(user_summary_from).collect()))
}

async fn get_user_detail(
    State(state): State<ApiState>,
    Path(username): Path<String>,
) -> ApiResult<Json<ApiResponse<UserDetailDto>>> {
    let view = state.services.rbac.get_user_detail(&username).await?;
    Ok(response::ok(UserDetailDto {
        user: user_summary_from(&view.user),
        devices: view.devices,
        licenses: view.licenses,
    }))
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
                speed_limit_override_mbs: body.speed_limit_override_mbs,
            },
        )
        .await?;
    Ok(response::ok(user_summary_from(&updated)))
}

async fn reset_user(
    State(state): State<ApiState>,
    Extension(claims): Extension<TokenClaims>,
    Path(username): Path<String>,
    Json(body): Json<ResetUserBody>,
) -> ApiResult<Json<ApiResponse<UserSummaryDto>>> {
    let updated = state
        .services
        .rbac
        .reset_user(
            &claims.sub,
            &claims.role,
            &username,
            body.reset_traffic,
            body.reset_duration,
            body.reset_devices,
        )
        .await?;
    Ok(response::ok(user_summary_from(&updated)))
}

async fn revoke_user_license(
    State(state): State<ApiState>,
    Extension(claims): Extension<TokenClaims>,
    Path((username, code)): Path<(String, String)>,
) -> ApiResult<Json<ApiResponse<RevokeUserLicenseResultDto>>> {
    let (user, license) = state
        .services
        .licenses
        .revoke_from_user(&claims.sub, &claims.role, &username, &code)
        .await?;
    Ok(response::ok(RevokeUserLicenseResultDto {
        user: user_summary_from(&user),
        license,
    }))
}

async fn toggle_device_ban(
    State(state): State<ApiState>,
    Extension(claims): Extension<TokenClaims>,
    Path((username, device_hash)): Path<(String, String)>,
) -> ApiResult<Json<ApiResponse<UserSummaryDto>>> {
    let updated = state
        .services
        .rbac
        .toggle_device_ban(&claims.sub, &claims.role, &username, &device_hash)
        .await?;
    Ok(response::ok(user_summary_from(&updated)))
}

async fn remove_user_device(
    State(state): State<ApiState>,
    Extension(claims): Extension<TokenClaims>,
    Path((username, device_hash)): Path<(String, String)>,
) -> ApiResult<Json<ApiResponse<UserSummaryDto>>> {
    let updated = state
        .services
        .rbac
        .remove_user_device(&claims.sub, &claims.role, &username, &device_hash)
        .await?;
    Ok(response::ok(user_summary_from(&updated)))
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
    Ok(response::ok(user_summary_from(&updated)))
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
    Ok(response::ok(KickResultDto {
        target: username,
        kicked,
    }))
}
