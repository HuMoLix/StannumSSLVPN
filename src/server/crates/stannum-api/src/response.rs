use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Serialize;
pub use stannum_protocol::{ApiResponse, ApiStatus};

pub fn ok<T: Serialize>(data: T) -> Json<ApiResponse<T>> {
    Json(ApiResponse::ok(data))
}

pub fn created<T: Serialize>(data: T) -> Response {
    (StatusCode::CREATED, Json(ApiResponse::created(data))).into_response()
}

pub fn error(status: StatusCode, error_code: impl Into<String>, message: impl Into<String>) -> Response {
    (status, Json(ApiResponse::error(status.as_u16(), error_code, message))).into_response()
}

pub fn error_with_data<T: Serialize>(
    status: StatusCode,
    error_code: impl Into<String>,
    message: impl Into<String>,
    data: T,
) -> Response {
    (
        status,
        Json(ApiResponse::error_with_data(
            status.as_u16(),
            error_code,
            message,
            data,
        )),
    )
        .into_response()
}
