//! POS-facing endpoints. Documented in
//! [`docs/integrations.md` §3.2](../../../../../docs/integrations.md#32-pos-terminals).
//!
//! These endpoints are not POS-only by construction — they sit on the same
//! generalized engine the ops back-office and storefronts use. The grouping
//! exists because the POS terminal's vocabulary (scan, sale, return-at-till)
//! is distinct enough to be worth its own module for clarity and JWT-scope
//! enforcement.

use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::routing::post;
use axum::{Json, Router};
use serde::{Deserialize, Serialize};

pub fn router() -> Router {
    Router::new()
        .route("/v1/units/scan", post(scan))
        .route("/v1/pos/sales", post(record_sale))
}

#[derive(Deserialize)]
pub struct ScanRequest {
    pub barcode: String,
    /// Optional location override. When omitted the JWT's
    /// `default_storefront_id` resolves the location.
    pub location_code: Option<String>,
}

#[derive(Serialize)]
pub struct ScanResponse {
    pub sku_code: String,
    pub on_hand: i64,
    pub available: i64,
    /// Present only for serialized SKUs.
    pub unit_id: Option<String>,
}

#[derive(Deserialize)]
pub struct PosSaleRequest {
    pub idempotency_key: String,
    /// Optional. Most terminals report a station id; floor-walker tablets and
    /// quick-sale flows may not. Constitution Article XI: no silent fallback —
    /// the engine doesn't pick one for you.
    pub station_id: Option<String>,
    pub cashier_user_id: String,
    pub lines: Vec<PosSaleLine>,
}

#[derive(Deserialize)]
pub struct PosSaleLine {
    pub sku_code: String,
    pub qty: i64,
    /// If the cart began with a reservation (the normal path), pass its id
    /// so we convert reserve → PosSale in one transaction. If omitted (rare:
    /// "quick sale" mode) the engine deducts directly.
    pub reservation_id: Option<String>,
}

#[derive(Serialize)]
pub struct PosSaleResponse {
    pub sale_id: String,
    pub ledger_entry_ids: Vec<i64>,
}

async fn scan(
    Json(_req): Json<ScanRequest>,
) -> Result<Json<ScanResponse>, StatusCode> {
    // TODO(M2): resolve sku from barcode, take advisory lock on (sku, location),
    // return current balance + unit-id if serialized.
    Err(StatusCode::NOT_IMPLEMENTED)
}

async fn record_sale(
    Json(_req): Json<PosSaleRequest>,
) -> impl IntoResponse {
    // TODO(M2): one transaction per request. For each line either:
    //   - reservation_id is set: insert (Commit, +qty) + (ReleaseReservation, -qty)
    //     + (PosSale, -qty) in one txn; or
    //   - no reservation: take advisory lock, check available, insert PosSale.
    // All under one idempotency_key on the cart level.
    StatusCode::NOT_IMPLEMENTED
}
