use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};

use crate::dto::gateway::GatewayNode;
use crate::error::ApiResult;
use crate::response::{self, ApiResponse};
use crate::state::ApiState;

pub fn router() -> Router<ApiState> {
    Router::new().route("/", get(list_gateways))
}

async fn list_gateways(
    State(state): State<ApiState>,
) -> ApiResult<Json<ApiResponse<Vec<GatewayNode>>>> {
    let list = state.services.gateways.list_gateways().await?;
    Ok(response::ok(list))
}
