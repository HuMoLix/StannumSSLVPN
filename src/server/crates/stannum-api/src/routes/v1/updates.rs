use axum::extract::{Query, State};
use axum::routing::get;
use axum::{Json, Router};

use crate::dto::update::{ReleaseCheckInfo, UpdateCheckQuery};
use crate::response::ApiResponse;
use crate::state::ApiState;

pub fn router() -> Router<ApiState> {
    Router::new().route("/check", get(check_update))
}

async fn check_update(
    State(state): State<ApiState>,
    Query(query): Query<UpdateCheckQuery>,
) -> Json<ApiResponse<ReleaseCheckInfo>> {
    let info = state.services.release.check_update(&query.version);
    ApiResponse::ok(info)
}
