//! REST API surface. Axum router + OpenAPI generation (utoipa). Handlers are
//! intentionally thin: parse → call service layer → map errors → JSON.
//!
//! The endpoints exposed here are consumer-agnostic — ops, POS terminals, and
//! storefronts all hit the same surface. See
//! [`docs/integrations.md`](../../../../docs/integrations.md) for the
//! per-consumer endpoint matrix.

pub mod error;
pub mod handlers;
pub mod state;

use axum::Router;

pub fn router() -> Router {
    Router::new()
        .merge(handlers::health::router())
        .merge(handlers::pos::router())
        .merge(handlers::transfers::router())
}
