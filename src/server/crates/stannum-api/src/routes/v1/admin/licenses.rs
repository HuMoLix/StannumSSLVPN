use axum::extract::{Path, State};
use axum::routing::{delete, get, post};
use axum::{Extension, Json, Router};
use stannum_domain::TokenClaims;

use crate::dto::admin::{DeletedDto, GenerateLicensesSpec, License};
use crate::error::ApiResult;
use crate::response::{self, ApiResponse};
use crate::state::ApiState;

pub fn router() -> Router<ApiState> {
    Router::new()
        .route("/", get(list_licenses).post(generate_licenses))
        .route("/{code}/revoke", post(revoke_license))
        .route("/{code}", delete(delete_license))
}

async fn list_licenses(
    State(state): State<ApiState>,
) -> ApiResult<Json<ApiResponse<Vec<License>>>> {
    Ok(response::ok(state.services.licenses.list().await?))
}

async fn generate_licenses(
    State(state): State<ApiState>,
    Extension(claims): Extension<TokenClaims>,
    Json(spec): Json<GenerateLicensesSpec>,
) -> ApiResult<Json<ApiResponse<Vec<License>>>> {
    let created = state.services.licenses.generate(&claims.sub, spec).await?;
    Ok(response::ok(created))
}

async fn revoke_license(
    State(state): State<ApiState>,
    Extension(claims): Extension<TokenClaims>,
    Path(code): Path<String>,
) -> ApiResult<Json<ApiResponse<License>>> {
    let updated = state.services.licenses.revoke(&claims.sub, &code).await?;
    Ok(response::ok(updated))
}

async fn delete_license(
    State(state): State<ApiState>,
    Extension(claims): Extension<TokenClaims>,
    Path(code): Path<String>,
) -> ApiResult<Json<ApiResponse<DeletedDto>>> {
    state.services.licenses.delete(&claims.sub, &code).await?;
    Ok(response::ok(DeletedDto { deleted: code }))
}
