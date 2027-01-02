use axum::extract::{Path, Query, State};
use axum::routing::{delete, get};
use axum::{Extension, Json, Router};
use serde::{Deserialize, Serialize};
use stannum_domain::{now_unix_secs, TokenClaims, TrafficAnalytics};

use crate::dto::admin::DeletedDto;
use crate::dto::gateway::{GatewayMetrics, GatewayNode};
use crate::error::ApiResult;
use crate::response::{self, ApiResponse};
use crate::state::ApiState;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DnsConfigDto {
    pub dns_servers: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrafficQuery {
    #[serde(default = "default_traffic_range")]
    pub range: String,
}

fn default_traffic_range() -> String {
    "1h".to_string()
}

pub fn router() -> Router<ApiState> {
    Router::new()
        .route("/", get(list_gateways).post(upsert_gateway))
        .route("/metrics", get(system_metrics))
        .route("/traffic", get(traffic_analytics))
        .route("/dns", get(get_dns_servers).put(update_dns_servers))
        .route("/{host}", delete(delete_gateway))
}

async fn traffic_analytics(
    State(state): State<ApiState>,
    Query(query): Query<TrafficQuery>,
) -> ApiResult<Json<ApiResponse<TrafficAnalytics>>> {
    let data = state
        .db
        .query_traffic_analytics(&query.range, now_unix_secs())?;
    Ok(response::ok(data))
}

async fn get_dns_servers(
    State(state): State<ApiState>,
) -> ApiResult<Json<ApiResponse<DnsConfigDto>>> {
    let dns_servers = state.services.gateways.get_dns_servers().await?;
    Ok(response::ok(DnsConfigDto { dns_servers }))
}

async fn update_dns_servers(
    State(state): State<ApiState>,
    Extension(claims): Extension<TokenClaims>,
    Json(body): Json<DnsConfigDto>,
) -> ApiResult<Json<ApiResponse<DnsConfigDto>>> {
    let dns_servers = state
        .services
        .gateways
        .update_dns_servers(&claims.sub, body.dns_servers)
        .await?;
    Ok(response::ok(DnsConfigDto { dns_servers }))
}

async fn list_gateways(
    State(state): State<ApiState>,
) -> ApiResult<Json<ApiResponse<Vec<GatewayNode>>>> {
    Ok(response::ok(state.services.gateways.list_gateways().await?))
}

async fn upsert_gateway(
    State(state): State<ApiState>,
    Json(node): Json<GatewayNode>,
) -> ApiResult<Json<ApiResponse<GatewayNode>>> {
    Ok(response::ok(
        state.services.gateways.upsert_gateway(node).await?,
    ))
}

async fn delete_gateway(
    State(state): State<ApiState>,
    Path(host): Path<String>,
) -> ApiResult<Json<ApiResponse<DeletedDto>>> {
    state.services.gateways.delete_gateway(&host).await?;
    Ok(response::ok(DeletedDto { deleted: host }))
}

async fn system_metrics(
    State(state): State<ApiState>,
) -> ApiResult<Json<ApiResponse<GatewayMetrics>>> {
    let m = state
        .services
        .gateways
        .system_metrics(&state.config.listen_addr.to_string())
        .await?;
    Ok(response::ok(m))
}
