use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};

use crate::dto::admin::RoleInfo;
use crate::error::ApiResult;
use crate::response::{self, ApiResponse};
use crate::state::ApiState;

pub fn router() -> Router<ApiState> {
    Router::new().route("/", get(list_roles))
}

async fn list_roles(
    State(state): State<ApiState>,
) -> ApiResult<Json<ApiResponse<Vec<RoleInfo>>>> {
    Ok(response::ok(state.services.rbac.list_roles().await?))
}
