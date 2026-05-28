use crate::error::{DomainError, DomainResult};
use crate::ids::{LedgerEntryId, LocationId, SkuId, TenantId};
use crate::ledger::StockLedgerEntry;
use crate::movement::MovementType;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// The cached projection of the ledger for one `(tenant, sku, location)`. This
/// table can be rebuilt from `stock_ledger_entries` at any point — that is the
/// whole reason it exists separately. It replaces the legacy `stock_availability`
/// table with its 15 manually-maintained columns that drift.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InventoryBalance {
    pub tenant_id: TenantId,
    pub sku_id: SkuId,
    pub location_id: LocationId,
    pub on_hand: i64,
    pub available: i64,
    pub committed: i64,
    pub reserved: i64,
    pub picked: i64,
    pub packaged: i64,
    pub in_transfer: i64,
    pub damaged: i64,
    pub quality_control: i64,
    pub lost: i64,
    pub returned_pending: i64,
    pub backordered: i64,
    /// Policy-defined buffer that should never be exposed to channels. Not a
    /// movement — set via `setSafetyStock` admin mutation.
    pub safety_stock: i64,
    /// Sum of open inbound transfers / PO receipts not yet delivered.
    pub incoming: i64,
    pub last_entry_id: Option<LedgerEntryId>,
    pub last_movement_at: Option<OffsetDateTime>,
    pub version: i64,
}

impl InventoryBalance {
    pub fn zero(tenant_id: TenantId, sku_id: SkuId, location_id: LocationId) -> Self {
        Self {
            tenant_id,
            sku_id,
            location_id,
            on_hand: 0,
            available: 0,
            committed: 0,
            reserved: 0,
            picked: 0,
            packaged: 0,
            in_transfer: 0,
            damaged: 0,
            quality_control: 0,
            lost: 0,
            returned_pending: 0,
            backordered: 0,
            safety_stock: 0,
            incoming: 0,
            last_entry_id: None,
            last_movement_at: None,
            version: 0,
        }
    }

    /// `available = on_hand - committed - reserved - safety_stock - damaged - quality_control`
    /// Recomputed at the end of every projection step.
    pub fn recompute_available(&mut self) {
        self.available = self.on_hand
            - self.committed
            - self.reserved
            - self.safety_stock
            - self.damaged
            - self.quality_control;
    }

    /// Returns the field that would go negative if the projection produced a
    /// negative value, or `None` if all components are >= 0.
    ///
    /// `available` is included: the legacy `stock_audit_all_2026-02-11.csv`
    /// shows the previous system happily produced negative `sellable_qty` —
    /// this check is the tripwire that catches over-reservation before it
    /// reaches Shopify.
    pub fn first_negative(&self) -> Option<(&'static str, i64)> {
        let pairs: [(&'static str, i64); 12] = [
            ("on_hand", self.on_hand),
            ("available", self.available),
            ("committed", self.committed),
            ("reserved", self.reserved),
            ("picked", self.picked),
            ("packaged", self.packaged),
            ("in_transfer", self.in_transfer),
            ("damaged", self.damaged),
            ("quality_control", self.quality_control),
            ("lost", self.lost),
            ("returned_pending", self.returned_pending),
            ("backordered", self.backordered),
        ];
        pairs.into_iter().find(|(_, v)| *v < 0)
    }
}

/// The single pure projection rule. Given a balance and a ledger entry, mutate
/// the balance to reflect the movement. This is the function that replaces 23
/// mutator methods in `application/models/stock_availability.php`.
///
/// **Exhaustiveness.** The compiler enforces every `MovementType` variant is
/// handled here. Adding a new movement without updating this function will not
/// compile.
///
/// **No-negative.** After applying the entry, balances are checked. If a field
/// would go negative we return [`DomainError::NegativeBalance`]. The caller —
/// the service layer with the transaction open — is expected to abort.
pub fn apply_to_balance(
    balance: &mut InventoryBalance,
    entry: &StockLedgerEntry,
) -> DomainResult<()> {
    use MovementType::*;

    let q = entry.quantity.abs();

    match entry.movement_type {
        // --- Inbound (on_hand goes up; new units land in OnHand or QC) ---
        Receipt | SupplierReturnReceipt | CustomerReturnReceipt | TransferReceipt
        | OpeningBalance => {
            balance.on_hand += q;
        }

        // --- Outbound (on_hand goes down; ledger qty is negative or absolute) ---
        SaleShipment | PosSale | SupplierReturnShipment | TransferShipment => {
            balance.on_hand -= q;
            // Sale/transfer shipments consume from committed (or, for PosSale, directly).
            // Caller is responsible for issuing the matching ReleaseCommitment if needed.
            if matches!(entry.movement_type, SaleShipment | TransferShipment) {
                balance.committed = (balance.committed - q).max(0);
            }
        }

        // --- Writeoffs (physical destruction; on_hand -, lost/damaged +) ---
        LossWriteOff => {
            balance.on_hand -= q;
            balance.lost += q;
        }
        DamageWriteOff => {
            balance.on_hand -= q;
            balance.damaged += q;
        }

        // --- Reservation lifecycle ---
        Reserve => {
            balance.reserved += q;
        }
        ReleaseReservation => {
            balance.reserved -= q;
        }
        Commit => {
            balance.committed += q;
            balance.reserved -= q;
        }
        ReleaseCommitment => {
            balance.committed -= q;
        }

        // --- QC ---
        QcPass => {
            balance.quality_control -= q;
        }
        QcFail => {
            balance.quality_control -= q;
            balance.damaged += q;
        }

        // --- Damage / loss state flips (no physical movement) ---
        MarkDamaged => {
            balance.damaged += q;
        }
        MarkUndamaged => {
            balance.damaged -= q;
        }
        MarkLost => {
            balance.lost += q;
        }
        MarkFound => {
            balance.lost -= q;
        }

        // --- Manual adjustments ---
        AdjustIn => {
            balance.on_hand += q;
        }
        AdjustOut => {
            balance.on_hand -= q;
        }

        // --- Rack / unrack: physical organization only, no balance change ---
        Rack | Unrack => {}
    }

    balance.recompute_available();
    balance.last_entry_id = Some(entry.id);
    balance.last_movement_at = Some(entry.occurred_at);
    balance.version += 1;

    if let Some((field, would_be)) = balance.first_negative() {
        return Err(DomainError::NegativeBalance { field, would_be });
    }
    Ok(())
}
