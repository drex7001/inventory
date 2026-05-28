use crate::ids::{
    BatchId, CorrelationId, IdempotencyKey, LedgerEntryId, LocationId, SkuId, TenantId, UnitId,
};
use crate::movement::MovementType;
use crate::stock_state::StockState;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// What kind of source document originated this ledger entry. Used together
/// with `source_doc_id` to trace a ledger row back to the business event that
/// caused it.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceDocType {
    Order,
    PurchaseOrder,
    Grn,
    Transfer,
    Adjustment,
    Return,
    Reservation,
    PosSale,
    Migration,
}

#[derive(Copy, Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActorKind {
    User,
    Service,
    System,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ActorRef {
    pub kind: ActorKind,
    /// User UUID, service name, or "system".
    pub id: String,
}

impl ActorRef {
    pub fn system() -> Self {
        Self { kind: ActorKind::System, id: "system".to_owned() }
    }

    pub fn service(name: impl Into<String>) -> Self {
        Self { kind: ActorKind::Service, id: name.into() }
    }

    pub fn user(id: impl Into<String>) -> Self {
        Self { kind: ActorKind::User, id: id.into() }
    }
}

/// Stable, machine-readable reasons for adjustments and writeoffs. Free-form
/// reason strings are allowed too, but standard codes here let reporting
/// aggregate cleanly.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ReasonCode(String);

impl ReasonCode {
    pub fn new(code: impl Into<String>) -> Self {
        Self(code.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

pub mod reason_codes {
    use super::ReasonCode;
    macro_rules! code { ($const:ident, $name:literal) => {
        pub fn $const() -> ReasonCode { ReasonCode::new($name) }
    } }
    code!(lost, "LOST");
    code!(damaged, "DAMAGED");
    code!(theft, "THEFT");
    code!(recount, "RECOUNT");
    code!(supplier_correction, "SUPPLIER_CORRECTION");
    code!(opening_balance, "OPENING_BALANCE");
    code!(migration_correction, "MIGRATION_CORRECTION");
    code!(qc_release, "QC_RELEASE");
    code!(promotion, "PROMOTION");
    code!(internal_use, "INTERNAL_USE");
    code!(scrap, "SCRAP");
}

/// Append-only ledger row. The single source of truth for stock movement.
///
/// Invariants:
/// - `quantity` is signed; non-zero (DB CHECK).
/// - If `unit_id.is_some()`, `quantity ∈ {-1, +1}` (DB CHECK).
/// - `idempotency_key` is UNIQUE per (tenant_id, idempotency_key) when present.
/// - The table grants no UPDATE or DELETE to `application_role`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StockLedgerEntry {
    pub id: LedgerEntryId,
    pub tenant_id: TenantId,
    pub occurred_at: OffsetDateTime,
    pub recorded_at: OffsetDateTime,
    pub sku_id: SkuId,
    pub location_id: LocationId,
    pub unit_id: Option<UnitId>,
    pub batch_id: Option<BatchId>,
    pub movement_type: MovementType,
    /// Signed delta. Positive for inflows to the (sku, location, state)
    /// bucket; negative for outflows.
    pub quantity: i64,
    pub from_state: Option<StockState>,
    pub to_state: Option<StockState>,
    pub source_doc_type: SourceDocType,
    pub source_doc_id: String,
    pub reason_code: Option<ReasonCode>,
    pub actor: ActorRef,
    pub idempotency_key: Option<IdempotencyKey>,
    pub correlation_id: CorrelationId,
    pub note: Option<String>,
}

impl StockLedgerEntry {
    /// Validate the entry's domain invariants. The DB CHECKs are the ultimate
    /// gatekeepers; this function lets the service layer fail fast without a
    /// round-trip.
    pub fn validate(&self) -> Result<(), crate::DomainError> {
        if self.quantity == 0 {
            return Err(crate::DomainError::ZeroQuantity(0));
        }
        if self.unit_id.is_some() && self.quantity.abs() != 1 {
            return Err(crate::DomainError::SerializedQuantityMustBeUnit(self.quantity));
        }
        if self.movement_type.requires_reason() && self.reason_code.is_none() {
            return Err(crate::DomainError::MissingReasonCode {
                movement: self.movement_type,
            });
        }
        Ok(())
    }
}
