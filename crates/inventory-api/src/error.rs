use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Serialize;

#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    #[error(transparent)]
    Domain(#[from] inventory_core::DomainError),
    #[error(transparent)]
    Sqlx(#[from] sqlx_re_export::Error),
    #[error("not found")]
    NotFound,
    #[error("unauthorized")]
    Unauthorized,
}

#[derive(Serialize)]
struct ErrorBody {
    error: String,
    detail: String,
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, error) = match &self {
            ApiError::Domain(inventory_core::DomainError::InsufficientStock { .. }) => {
                (StatusCode::CONFLICT, "insufficient_stock")
            }
            ApiError::Domain(inventory_core::DomainError::NegativeBalance { .. }) => {
                (StatusCode::CONFLICT, "negative_balance")
            }
            ApiError::Domain(_) => (StatusCode::BAD_REQUEST, "domain_error"),
            ApiError::Sqlx(_) => (StatusCode::INTERNAL_SERVER_ERROR, "internal"),
            ApiError::NotFound => (StatusCode::NOT_FOUND, "not_found"),
            ApiError::Unauthorized => (StatusCode::UNAUTHORIZED, "unauthorized"),
        };
        let body = ErrorBody { error: error.to_string(), detail: self.to_string() };
        (status, Json(body)).into_response()
    }
}

// Indirection so we don't pull sqlx into inventory-api directly (it comes
// through inventory-db). Keeps the import clean.
mod sqlx_re_export {
    pub use inventory_db::sqlx::Error;
}
