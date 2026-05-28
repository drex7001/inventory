use crate::ids::{
    IdempotencyKey, LocationId, OrderId, ReservationId, SkuId, TenantId,
};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

#[derive(Copy, Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReservationState {
    Pending,
    Committed,
    Released,
    Expired,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ReservationSource {
    Cart { cart_id: String },
    Pos { user_id: String, station: Option<String> },
    OrderHold { order_id: OrderId },
    TransferHold { transfer_id: String },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Reservation {
    pub id: ReservationId,
    pub tenant_id: TenantId,
    pub sku_id: SkuId,
    pub location_id: LocationId,
    pub qty: i64,
    pub state: ReservationState,
    pub source: ReservationSource,
    pub expires_at: Option<OffsetDateTime>,
    pub idempotency_key: IdempotencyKey,
    pub created_by: String,
    pub created_at: OffsetDateTime,
}

impl Reservation {
    pub fn is_expired(&self, now: OffsetDateTime) -> bool {
        matches!(self.state, ReservationState::Pending)
            && self.expires_at.is_some_and(|e| e <= now)
    }
}
