//! Inter-warehouse transfer endpoints. Documented in
//! [`docs/warehouses.md`](../../../../../docs/warehouses.md#transfer-state-machine).
//!
//! The state machine itself lives in [`inventory_core::transfer`]; these
//! handlers are thin wrappers that call it inside a transaction.

use axum::http::StatusCode;
use axum::routing::post;
use axum::{Json, Router};
use inventory_core::TransferState;
use serde::{Deserialize, Serialize};

pub fn router() -> Router {
    Router::new()
        .route("/v1/transfers", post(create))
        .route("/v1/transfers/:id/items", post(add_items))
        .route("/v1/transfers/:id/ship", post(ship))
        .route("/v1/transfers/:id/receive", post(receive))
        .route("/v1/transfers/:id/cancel", post(cancel))
}

#[derive(Deserialize)]
pub struct CreateTransferRequest {
    pub idempotency_key: String,
    pub from_location_code: String,
    pub to_location_code: String,
    pub description: Option<String>,
}

#[derive(Serialize)]
pub struct TransferResponse {
    pub id: String,
    pub state: TransferState,
}

#[derive(Deserialize)]
pub struct AddItemsRequest {
    pub items: Vec<AddItemLine>,
}

#[derive(Deserialize)]
pub struct AddItemLine {
    pub sku_code: String,
    pub qty: i64,
    /// For serialized SKUs: scan the unit's serial number. For non-serialized,
    /// omit.
    pub serial_number: Option<String>,
}

#[derive(Deserialize)]
pub struct ShipRequest {
    pub idempotency_key: String,
    pub shipped_by: String,
}

#[derive(Deserialize)]
pub struct ReceiveRequest {
    pub idempotency_key: String,
    pub received_by: String,
    /// If a receiving discrepancy is found, the operator records it here. The
    /// engine writes a separate `AdjustOut` ledger entry at destination with
    /// reason `TRANSFER_DISCREPANCY` for any missing units.
    pub discrepancies: Option<Vec<DiscrepancyLine>>,
}

#[derive(Deserialize)]
pub struct DiscrepancyLine {
    pub sku_code: String,
    pub expected_qty: i64,
    pub received_qty: i64,
}

#[derive(Deserialize)]
pub struct CancelRequest {
    pub idempotency_key: String,
    pub reason: String,
}

// All handlers are M2 stubs. Real impls land with the M2 cutover.

async fn create(
    Json(_req): Json<CreateTransferRequest>,
) -> Result<Json<TransferResponse>, StatusCode> {
    Err(StatusCode::NOT_IMPLEMENTED)
}

async fn add_items(Json(_req): Json<AddItemsRequest>) -> StatusCode {
    StatusCode::NOT_IMPLEMENTED
}

async fn ship(Json(_req): Json<ShipRequest>) -> StatusCode {
    // TODO(M2): TransferState::Processing.transition(InTransit)
    //   + insert TransferShipment ledger entry at from_location
    //   + update transfer row with shipment_entry_id
    StatusCode::NOT_IMPLEMENTED
}

async fn receive(Json(_req): Json<ReceiveRequest>) -> StatusCode {
    // TODO(M2): TransferState::InTransit.transition(Completed)
    //   + insert TransferReceipt ledger entry at to_location
    //   + handle discrepancies as AdjustOut at to_location
    StatusCode::NOT_IMPLEMENTED
}

async fn cancel(Json(_req): Json<CancelRequest>) -> StatusCode {
    // TODO(M2): TransferState::*.transition(Cancelled). If already shipped,
    // also issue a reversing TransferReceipt at from_location under the same
    // correlation_id.
    StatusCode::NOT_IMPLEMENTED
}
