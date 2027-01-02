use axum::extract::State;
use axum::routing::get;
use axum::{Extension, Json, Router};
use stannum_domain::TokenClaims;

use crate::dto::profile::UserProfileView;
use crate::error::ApiResult;
use crate::response::{self, ApiResponse};
use crate::state::ApiState;

pub fn router() -> Router<ApiState> {
    Router::new().route("/", get(get_profile))
}

async fn get_profile(
    State(state): State<ApiState>,
    Extension(claims): Extension<TokenClaims>,
) -> ApiResult<Json<ApiResponse<UserProfileView>>> {
    let view = state.services.profile.get_profile(&claims.sub).await?;
    Ok(response::ok(view))
}
