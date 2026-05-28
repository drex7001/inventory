use serde::{Deserialize, Serialize};

/// Every physical or logical state a stocked unit can occupy. The legacy CodeIgniter
/// system encoded these as ad-hoc string literals in `inventory.po_out_number`
/// (`'MANUAL_SALE'`, `'LOST'`, …). Here they are a typed enum the compiler enforces
/// to be exhaustively handled wherever it is matched.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StockState {
    /// Physically present and sellable.
    OnHand,
    /// Allocated to a confirmed order, not yet shipped.
    Committed,
    /// Soft hold (cart, POS) with an expiry.
    Reserved,
    /// Pulled from a rack/shelf, awaiting pack.
    Picked,
    /// In a shipment waiting handoff to a carrier.
    Packaged,
    /// Moving between two of our own locations.
    InTransfer,
    /// Received but awaiting inspection.
    QualityControl,
    Damaged,
    Lost,
    ReturnedPendingInspection,
    /// Demand accepted without stock.
    Backordered,
    /// Terminal — shipped to a customer.
    Shipped,
    /// Terminal — shipped back to a supplier.
    ReturnedToSupplier,
}

impl StockState {
    /// All the states a balance projection tracks. Used by `apply_to_balance`.
    pub const ALL: &'static [StockState] = &[
        StockState::OnHand,
        StockState::Committed,
        StockState::Reserved,
        StockState::Picked,
        StockState::Packaged,
        StockState::InTransfer,
        StockState::QualityControl,
        StockState::Damaged,
        StockState::Lost,
        StockState::ReturnedPendingInspection,
        StockState::Backordered,
        StockState::Shipped,
        StockState::ReturnedToSupplier,
    ];

    /// Whether a unit in this state contributes to `on_hand` (physically present).
    pub fn is_physically_present(self) -> bool {
        use StockState::*;
        matches!(
            self,
            OnHand
                | Committed
                | Reserved
                | Picked
                | Packaged
                | InTransfer
                | QualityControl
                | Damaged
                | ReturnedPendingInspection
        )
    }
}
