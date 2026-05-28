use serde::{Deserialize, Serialize};

/// The only set of stock movements the engine understands. Every ledger entry
/// names exactly one of these. The `apply_to_balance` projection is exhaustive
/// over this enum — adding a new variant forces the compiler to handle it in
/// every projection rule.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MovementType {
    // Inbound (physical units arrive at a location)
    Receipt,
    SupplierReturnReceipt,
    CustomerReturnReceipt,
    TransferReceipt,
    /// Migration-only; seeds the ledger from legacy `stock_availability`.
    OpeningBalance,

    // Outbound (physical units leave a location)
    SaleShipment,
    PosSale,
    SupplierReturnShipment,
    TransferShipment,
    LossWriteOff,
    DamageWriteOff,

    // Internal state changes (no physical movement, just a state transition)
    Reserve,
    ReleaseReservation,
    Commit,
    ReleaseCommitment,
    QcPass,
    QcFail,
    MarkDamaged,
    MarkUndamaged,
    MarkLost,
    MarkFound,
    /// Manual adjustment up — requires reason code.
    AdjustIn,
    /// Manual adjustment down — requires reason code.
    AdjustOut,
    Rack,
    Unrack,
}

impl MovementType {
    /// Movements that require a reason code on the ledger entry.
    pub fn requires_reason(self) -> bool {
        use MovementType::*;
        matches!(
            self,
            AdjustIn | AdjustOut | LossWriteOff | DamageWriteOff | MarkLost | MarkDamaged
        )
    }

    /// Whether the movement affects on_hand (changes physical presence).
    pub fn is_physical(self) -> bool {
        use MovementType::*;
        matches!(
            self,
            Receipt
                | SupplierReturnReceipt
                | CustomerReturnReceipt
                | TransferReceipt
                | OpeningBalance
                | SaleShipment
                | PosSale
                | SupplierReturnShipment
                | TransferShipment
                | LossWriteOff
                | DamageWriteOff
        )
    }

    /// Whether the movement should emit a storefront outbox row for sync.
    /// Internal state transitions (Reserve, Commit) do affect `available`
    /// and therefore the displayed quantity on storefronts.
    pub fn affects_storefront_qty(self) -> bool {
        use MovementType::*;
        !matches!(self, Rack | Unrack | QcPass | QcFail | MarkUndamaged | MarkFound)
    }
}
