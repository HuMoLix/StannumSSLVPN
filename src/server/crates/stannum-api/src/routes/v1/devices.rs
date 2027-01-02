use axum::extract::State;
use axum::routing::{get, post};
use axum::{Extension, Json, Router};
use stannum_domain::TokenClaims;

use crate::dto::device::{DeviceBinding, UnbindResultDto};
use crate::error::ApiResult;
use crate::response::{self, ApiResponse};
use crate::state::ApiState;

pub fn router() -> Router<ApiState> {
    Router::new()
        .route("/", get(list_my_devices))
        .route("/unbind", post(unbind_my_device))
}

async fn list_my_devices(
    State(state): State<ApiState>,
    Extension(claims): Extension<TokenClaims>,
) -> ApiResult<Json<ApiResponse<Vec<DeviceBinding>>>> {
    let list = state.services.devices.list_user_devices(&claims.sub).await?;
    Ok(response::ok(list))
}

async fn unbind_my_device(
    State(state): State<ApiState>,
    Extension(claims): Extension<TokenClaims>,
) -> ApiResult<Json<ApiResponse<UnbindResultDto>>> {
    let (unbind_remaining, unbind_quota) =
        state.services.devices.unbind_user_device(&claims.sub).await?;
    Ok(response::ok(UnbindResultDto {
        unbind_remaining,
        unbind_quota,
    }))
}
