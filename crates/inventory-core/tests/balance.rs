use inventory_core::{
    apply_to_balance, ActorRef, CorrelationId, InventoryBalance, LedgerEntryId, LocationId,
    MovementType, ReasonCode, SkuId, SourceDocType, StockLedgerEntry, TenantId,
};
use time::OffsetDateTime;

fn entry(
    movement: MovementType,
    qty: i64,
    reason: Option<ReasonCode>,
) -> StockLedgerEntry {
    StockLedgerEntry {
        id: LedgerEntryId::new(),
        tenant_id: TenantId::new(),
        occurred_at: OffsetDateTime::now_utc(),
        recorded_at: OffsetDateTime::now_utc(),
        sku_id: SkuId::new(),
        location_id: LocationId::new(),
        unit_id: None,
        batch_id: None,
        movement_type: movement,
        quantity: qty,
        from_state: None,
        to_state: None,
        source_doc_type: SourceDocType::Adjustment,
        source_doc_id: "test".to_owned(),
        reason_code: reason,
        actor: ActorRef::system(),
        idempotency_key: None,
        correlation_id: CorrelationId::new(),
        note: None,
    }
}

fn fresh_balance() -> InventoryBalance {
    InventoryBalance::zero(TenantId::new(), SkuId::new(), LocationId::new())
}

#[test]
fn receipt_increases_on_hand_and_available() {
    let mut bal = fresh_balance();
    apply_to_balance(&mut bal, &entry(MovementType::Receipt, 10, None)).unwrap();
    assert_eq!(bal.on_hand, 10);
    assert_eq!(bal.available, 10);
    assert_eq!(bal.version, 1);
}

#[test]
fn reserve_drops_available_but_not_on_hand() {
    let mut bal = fresh_balance();
    apply_to_balance(&mut bal, &entry(MovementType::Receipt, 10, None)).unwrap();
    apply_to_balance(&mut bal, &entry(MovementType::Reserve, 3, None)).unwrap();
    assert_eq!(bal.on_hand, 10);
    assert_eq!(bal.reserved, 3);
    assert_eq!(bal.available, 7);
}

#[test]
fn commit_moves_reserved_to_committed() {
    let mut bal = fresh_balance();
    apply_to_balance(&mut bal, &entry(MovementType::Receipt, 10, None)).unwrap();
    apply_to_balance(&mut bal, &entry(MovementType::Reserve, 3, None)).unwrap();
    apply_to_balance(&mut bal, &entry(MovementType::Commit, 3, None)).unwrap();
    assert_eq!(bal.reserved, 0);
    assert_eq!(bal.committed, 3);
    assert_eq!(bal.available, 7);
}

#[test]
fn sale_shipment_deducts_on_hand_and_clears_commitment() {
    let mut bal = fresh_balance();
    apply_to_balance(&mut bal, &entry(MovementType::Receipt, 10, None)).unwrap();
    apply_to_balance(&mut bal, &entry(MovementType::Reserve, 3, None)).unwrap();
    apply_to_balance(&mut bal, &entry(MovementType::Commit, 3, None)).unwrap();
    apply_to_balance(&mut bal, &entry(MovementType::SaleShipment, 3, None)).unwrap();
    assert_eq!(bal.on_hand, 7);
    assert_eq!(bal.committed, 0);
    assert_eq!(bal.available, 7);
}

#[test]
fn pos_sale_skips_commitment() {
    let mut bal = fresh_balance();
    apply_to_balance(&mut bal, &entry(MovementType::Receipt, 10, None)).unwrap();
    apply_to_balance(&mut bal, &entry(MovementType::PosSale, 2, None)).unwrap();
    assert_eq!(bal.on_hand, 8);
    assert_eq!(bal.available, 8);
}

#[test]
fn loss_writeoff_increments_lost() {
    let mut bal = fresh_balance();
    apply_to_balance(&mut bal, &entry(MovementType::Receipt, 10, None)).unwrap();
    apply_to_balance(
        &mut bal,
        &entry(MovementType::LossWriteOff, 4, Some(ReasonCode::new("LOST"))),
    )
    .unwrap();
    assert_eq!(bal.on_hand, 6);
    assert_eq!(bal.lost, 4);
}

#[test]
fn damage_writeoff_increments_damaged() {
    let mut bal = fresh_balance();
    apply_to_balance(&mut bal, &entry(MovementType::Receipt, 10, None)).unwrap();
    apply_to_balance(
        &mut bal,
        &entry(MovementType::DamageWriteOff, 2, Some(ReasonCode::new("DAMAGED"))),
    )
    .unwrap();
    assert_eq!(bal.on_hand, 8);
    assert_eq!(bal.damaged, 2);
    // damaged units reduce available (per recompute_available formula)
    assert_eq!(bal.available, 6);
}

#[test]
fn over_reserve_drives_available_negative_and_errors() {
    let mut bal = fresh_balance();
    apply_to_balance(&mut bal, &entry(MovementType::Receipt, 3, None)).unwrap();
    // available is 3; reserving 5 must be rejected by the projection.
    let err = apply_to_balance(&mut bal, &entry(MovementType::Reserve, 5, None)).unwrap_err();
    assert!(matches!(err, inventory_core::DomainError::NegativeBalance { .. }));
}

#[test]
fn rack_and_unrack_dont_change_quantities() {
    let mut bal = fresh_balance();
    apply_to_balance(&mut bal, &entry(MovementType::Receipt, 5, None)).unwrap();
    let snapshot = bal.clone();
    apply_to_balance(&mut bal, &entry(MovementType::Rack, 5, None)).unwrap();
    apply_to_balance(&mut bal, &entry(MovementType::Unrack, 5, None)).unwrap();
    // Only version + last_movement_at change.
    assert_eq!(bal.on_hand, snapshot.on_hand);
    assert_eq!(bal.available, snapshot.available);
    assert_eq!(bal.version, snapshot.version + 2);
}

#[test]
fn zero_quantity_entry_fails_validate() {
    let e = entry(MovementType::Receipt, 0, None);
    assert!(matches!(
        e.validate(),
        Err(inventory_core::DomainError::ZeroQuantity(_))
    ));
}

#[test]
fn serialized_entry_with_non_unit_quantity_fails_validate() {
    let mut e = entry(MovementType::Receipt, 5, None);
    e.unit_id = Some(inventory_core::UnitId::new());
    assert!(matches!(
        e.validate(),
        Err(inventory_core::DomainError::SerializedQuantityMustBeUnit(_))
    ));
}

#[test]
fn writeoffs_require_reason_code() {
    let e = entry(MovementType::LossWriteOff, 1, None);
    assert!(matches!(
        e.validate(),
        Err(inventory_core::DomainError::MissingReasonCode { .. })
    ));
}

// --- proptest invariants ---

use proptest::prelude::*;

prop_compose! {
    fn inbound_receipt()(qty in 1i64..1000) -> StockLedgerEntry {
        entry(MovementType::Receipt, qty, None)
    }
}

proptest! {
    /// For any sequence of receipts, on_hand == sum(quantities) and balance
    /// components remain non-negative.
    #[test]
    fn receipts_sum_to_on_hand(entries in proptest::collection::vec(inbound_receipt(), 1..50)) {
        let mut bal = fresh_balance();
        let mut expected = 0i64;
        for e in &entries {
            expected += e.quantity;
            apply_to_balance(&mut bal, e).unwrap();
        }
        prop_assert_eq!(bal.on_hand, expected);
        prop_assert_eq!(bal.available, expected);
        prop_assert!(bal.first_negative().is_none());
    }
}

prop_compose! {
    /// A "valid" reserve under a known on_hand. Cap qty to avoid driving negative.
    fn reserve_within(cap: i64)(qty in 1i64..=cap) -> StockLedgerEntry {
        entry(MovementType::Reserve, qty, None)
    }
}

proptest! {
    /// Reserve never drives `available` below zero when caller respects the
    /// available budget. The projection always recomputes available from
    /// on_hand minus the deduction states.
    #[test]
    fn reservation_invariant(receipt in 100i64..1000) {
        let mut bal = fresh_balance();
        apply_to_balance(&mut bal, &entry(MovementType::Receipt, receipt, None)).unwrap();
        // Reserve a quarter of what was received; must remain consistent.
        let q = receipt / 4;
        if q > 0 {
            apply_to_balance(&mut bal, &entry(MovementType::Reserve, q, None)).unwrap();
            prop_assert_eq!(bal.reserved, q);
            prop_assert_eq!(bal.available, receipt - q);
            prop_assert_eq!(bal.on_hand, receipt);
        }
    }
}

proptest! {
    /// Reserve then ReleaseReservation must round-trip to the original balance
    /// (modulo version + last_movement_at).
    #[test]
    fn reserve_release_round_trip(receipt in 10i64..1000, q in 1i64..10) {
        let mut bal = fresh_balance();
        apply_to_balance(&mut bal, &entry(MovementType::Receipt, receipt, None)).unwrap();
        let before = (bal.on_hand, bal.available, bal.reserved, bal.committed);
        apply_to_balance(&mut bal, &entry(MovementType::Reserve, q, None)).unwrap();
        apply_to_balance(&mut bal, &entry(MovementType::ReleaseReservation, q, None)).unwrap();
        let after = (bal.on_hand, bal.available, bal.reserved, bal.committed);
        prop_assert_eq!(before, after);
    }
}
