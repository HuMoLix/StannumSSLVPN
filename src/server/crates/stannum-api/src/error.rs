use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use stannum_domain::DomainError;

#[derive(Debug)]
pub struct ApiError {
    pub status: StatusCode,
    pub code: &'static str,
    pub message: String,
}

impl ApiError {
    pub fn unauthorized(msg: impl Into<String>) -> Self {
        Self {
            status: StatusCode::UNAUTHORIZED,
            code: "UNAUTHORIZED",
            message: msg.into(),
        }
    }

    pub fn forbidden(msg: impl Into<String>) -> Self {
        Self {
            status: StatusCode::FORBIDDEN,
            code: "FORBIDDEN",
            message: msg.into(),
        }
    }

    pub fn bad_request(msg: impl Into<String>) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            code: "BAD_REQUEST",
            message: msg.into(),
        }
    }
}

impl From<DomainError> for ApiError {
    fn from(err: DomainError) -> Self {
        match err {
            DomainError::Unauthorized(m) => Self {
                status: StatusCode::UNAUTHORIZED,
                code: "UNAUTHORIZED",
                message: m,
            },
            DomainError::Forbidden(m) => Self {
                status: StatusCode::FORBIDDEN,
                code: "FORBIDDEN",
                message: m,
            },
            DomainError::UserBanned(m) => Self {
                status: StatusCode::FORBIDDEN,
                code: "USER_BANNED",
                message: m,
            },
            DomainError::NotFound(m) => Self {
                status: StatusCode::NOT_FOUND,
                code: "NOT_FOUND",
                message: m,
            },
            DomainError::Conflict(m) => Self {
                status: StatusCode::CONFLICT,
                code: "CONFLICT",
                message: m,
            },
            DomainError::Validation(m) => Self {
                status: StatusCode::BAD_REQUEST,
                code: "VALIDATION_ERROR",
                message: m,
            },
            DomainError::RateLimited(m) => Self {
                status: StatusCode::TOO_MANY_REQUESTS,
                code: "RATE_LIMITED",
                message: m,
            },
            DomainError::QuotaExceeded(m) => Self {
                status: StatusCode::PAYMENT_REQUIRED,
                code: "QUOTA_EXCEEDED",
                message: m,
            },
            DomainError::Internal(m) => Self {
                status: StatusCode::INTERNAL_SERVER_ERROR,
                code: "INTERNAL_ERROR",
                message: m,
            },
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        crate::response::error(self.status, self.code, self.message)
    }
}

pub type ApiResult<T> = Result<T, ApiError>;
