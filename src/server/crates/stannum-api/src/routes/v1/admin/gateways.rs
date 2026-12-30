use axum::extract::{Path, State};
use axum::routing::{delete, get};
use axum::{Json, Router};

use crate::dto::admin::DeletedDto;
use crate::dto::gateway::{GatewayMetrics, GatewayNode};
use crate::error::ApiResult;
use crate::response::ApiResponse;
use crate::state::ApiState;

pub fn router() -> Router<ApiState> {
    Router::new()
        .route("/", get(list_gateways).post(upsert_gateway))
        .route("/metrics", get(system_metrics))
        .route("/{host}", delete(delete_gateway))
}

async fn list_gateways(
    State(state): State<ApiState>,
) -> ApiResult<Json<ApiResponse<Vec<GatewayNode>>>> {
    Ok(ApiResponse::ok(state.services.gateways.list_gateways().await?))
}

async fn upsert_gateway(
    State(state): State<ApiState>,
    Json(node): Json<GatewayNode>,
) -> ApiResult<Json<ApiResponse<GatewayNode>>> {
    Ok(ApiResponse::ok(
        state.services.gateways.upsert_gateway(node).await?,
    ))
}

async fn delete_gateway(
    State(state): State<ApiState>,
    Path(host): Path<String>,
) -> ApiResult<Json<ApiResponse<DeletedDto>>> {
    state.services.gateways.delete_gateway(&host).await?;
    Ok(ApiResponse::ok(DeletedDto { deleted: host }))
}

async fn system_metrics(
    State(state): State<ApiState>,
) -> ApiResult<Json<ApiResponse<GatewayMetrics>>> {
    let m = state
        .services
        .gateways
        .system_metrics(&state.config.listen_addr.to_string())
        .await?;
    Ok(ApiResponse::ok(m))
}
