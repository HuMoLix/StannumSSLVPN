use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::{Extension, Json, Router};
use stannum_domain::TokenClaims;

use crate::dto::device::DeviceBinding;
use crate::error::ApiResult;
use crate::response::{self, ApiResponse};
use crate::state::ApiState;

pub fn router() -> Router<ApiState> {
    Router::new()
        .route("/", get(list_all_devices))
        .route("/{username}/unbind", post(admin_unbind_user))
}

async fn list_all_devices(
    State(state): State<ApiState>,
) -> ApiResult<Json<ApiResponse<Vec<DeviceBinding>>>> {
    let list = state.services.devices.list_all_devices().await?;
    Ok(response::ok(list))
}

async fn admin_unbind_user(
    State(state): State<ApiState>,
    Extension(claims): Extension<TokenClaims>,
    Path(username): Path<String>,
) -> ApiResult<Json<ApiResponse<serde_json::Value>>> {
    let count = state
        .services
        .devices
        .admin_unbind_user(&claims.sub, &username)
        .await?;
    Ok(response::ok(serde_json::json!({
        "username": username,
        "unbound": count
    })))
}
