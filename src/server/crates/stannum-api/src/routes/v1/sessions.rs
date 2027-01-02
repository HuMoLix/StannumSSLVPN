use axum::extract::State;
use axum::routing::get;
use axum::{Extension, Json, Router};
use stannum_domain::TokenClaims;

use crate::dto::session::SessionRecord;
use crate::error::ApiResult;
use crate::response::{self, ApiResponse};
use crate::state::ApiState;

pub fn router() -> Router<ApiState> {
    Router::new().route("/", get(list_my_sessions))
}

async fn list_my_sessions(
    State(state): State<ApiState>,
    Extension(claims): Extension<TokenClaims>,
) -> ApiResult<Json<ApiResponse<Vec<SessionRecord>>>> {
    let list = state.services.sessions.list_user_sessions(&claims.sub).await?;
    Ok(response::ok(list))
}
