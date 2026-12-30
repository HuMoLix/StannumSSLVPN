use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};

use crate::dto::admin::AuditLogEntry;
use crate::dto::admin::AuditQuery;
use crate::error::ApiResult;
use crate::response::ApiResponse;
use crate::state::ApiState;
use axum::extract::Query;

pub fn router() -> Router<ApiState> {
    Router::new().route("/", get(list_audit_logs))
}

async fn list_audit_logs(
    State(state): State<ApiState>,
    Query(query): Query<AuditQuery>,
) -> ApiResult<Json<ApiResponse<Vec<AuditLogEntry>>>> {
    let logs = state.services.audit.list(query.limit).await?;
    Ok(ApiResponse::ok(logs))
}
