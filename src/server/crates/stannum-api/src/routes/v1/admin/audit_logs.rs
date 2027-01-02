use axum::extract::{Query, State};
use axum::routing::get;
use axum::{Json, Router};
use stannum_domain::BehaviorAuditResponse;

use crate::dto::admin::{AuditLogEntry, AuditQuery, BehaviorAuditQuery};
use crate::error::ApiResult;
use crate::response::{self, ApiResponse};
use crate::state::ApiState;

pub fn router() -> Router<ApiState> {
    Router::new()
        .route("/", get(list_audit_logs))
        .route("/behavior", get(get_behavior_audit))
}

async fn list_audit_logs(
    State(state): State<ApiState>,
    Query(query): Query<AuditQuery>,
) -> ApiResult<Json<ApiResponse<Vec<AuditLogEntry>>>> {
    let logs = state.services.audit.list(query.limit).await?;
    Ok(response::ok(logs))
}

async fn get_behavior_audit(
    State(state): State<ApiState>,
    Query(query): Query<BehaviorAuditQuery>,
) -> ApiResult<Json<ApiResponse<BehaviorAuditResponse>>> {
    let online_telemetry = state.services.gateways.live_client_telemetry().await;
    let res = state.db.query_behavior_audit(
        query.username.as_deref(),
        &query.range,
        query.q.as_deref(),
        query.limit,
        &online_telemetry,
    )?;
    Ok(response::ok(res))
}
