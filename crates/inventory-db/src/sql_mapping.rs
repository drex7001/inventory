//! Maps `inventory-core` enums to/from Postgres `TEXT` representations. We
//! deliberately do not put `sqlx::Type` derives on the core enums because
//! `inventory-core` is meant to stay free of I/O dependencies.
//!
//! Migration `..._stock_ledger_entries.up.sql` declares matching Postgres
//! enum types; the conversions below keep both sides honest.

use inventory_core::{MovementType, StockState};

pub fn movement_type_to_sql(m: MovementType) -> &'static str {
    use MovementType::*;
    match m {
        Receipt => "receipt",
        SupplierReturnReceipt => "supplier_return_receipt",
        CustomerReturnReceipt => "customer_return_receipt",
        TransferReceipt => "transfer_receipt",
        OpeningBalance => "opening_balance",
        SaleShipment => "sale_shipment",
        PosSale => "pos_sale",
        SupplierReturnShipment => "supplier_return_shipment",
        TransferShipment => "transfer_shipment",
        LossWriteOff => "loss_write_off",
        DamageWriteOff => "damage_write_off",
        Reserve => "reserve",
        ReleaseReservation => "release_reservation",
        Commit => "commit_",
        ReleaseCommitment => "release_commitment",
        QcPass => "qc_pass",
        QcFail => "qc_fail",
        MarkDamaged => "mark_damaged",
        MarkUndamaged => "mark_undamaged",
        MarkLost => "mark_lost",
        MarkFound => "mark_found",
        AdjustIn => "adjust_in",
        AdjustOut => "adjust_out",
        Rack => "rack",
        Unrack => "unrack",
    }
}

pub fn stock_state_to_sql(s: StockState) -> &'static str {
    use StockState::*;
    match s {
        OnHand => "on_hand",
        Committed => "committed",
        Reserved => "reserved",
        Picked => "picked",
        Packaged => "packaged",
        InTransfer => "in_transfer",
        QualityControl => "quality_control",
        Damaged => "damaged",
        Lost => "lost",
        ReturnedPendingInspection => "returned_pending_inspection",
        Backordered => "backordered",
        Shipped => "shipped",
        ReturnedToSupplier => "returned_to_supplier",
    }
}
