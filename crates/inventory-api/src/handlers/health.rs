use axum::{routing::get, Router};

pub fn router() -> Router {
    Router::new()
        .route("/v1/health/live", get(live))
        .route("/v1/health/ready", get(ready))
}

async fn live() -> &'static str {
    "ok"
}

/// Ready probe. In the full implementation this checks DB + each configured
/// adapter. Today it's a stub so the contract is in place.
async fn ready() -> &'static str {
    "ok"
}
