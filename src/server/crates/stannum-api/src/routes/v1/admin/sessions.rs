use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::{Extension, Json, Router};
use stannum_domain::TokenClaims;

use crate::dto::session::{KickResultDto, SessionRecord};
use crate::error::ApiResult;
use crate::response::{self, ApiResponse};
use crate::state::ApiState;

pub fn router() -> Router<ApiState> {
    Router::new()
        .route("/", get(list_sessions))
        .route("/{session_id}/kick", post(kick_session))
}

async fn list_sessions(
    State(state): State<ApiState>,
) -> ApiResult<Json<ApiResponse<Vec<SessionRecord>>>> {
    Ok(response::ok(
        state.services.sessions.list_all_sessions().await?,
    ))
}

async fn kick_session(
    State(state): State<ApiState>,
    Extension(claims): Extension<TokenClaims>,
    Path(session_id): Path<String>,
) -> ApiResult<Json<ApiResponse<KickResultDto>>> {
    let ok = state
        .services
        .sessions
        .kick_session(&claims.sub, &session_id)
        .await?;
    Ok(response::ok(KickResultDto {
        target: session_id,
        kicked: usize::from(ok),
    }))
}
