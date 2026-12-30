use axum::extract::Request;
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use stannum_domain::{is_admin_role, TokenClaims};

use crate::error::ApiError;

pub async fn require_admin(req: Request, next: Next) -> Response {
    let Some(claims) = req.extensions().get::<TokenClaims>() else {
        return ApiError::unauthorized("缺少认证上下文").into_response();
    };
    if !is_admin_role(&claims.role) {
        return ApiError::forbidden("无权访问管理面板").into_response();
    }
    next.run(req).await
}
