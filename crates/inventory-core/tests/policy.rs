use inventory_core::{
    apply_to_balance, compute_display_quantity, ActorRef, ChannelCredentials,
    ChannelExposureMode, ChannelInventoryPolicy, ChannelKind, CorrelationId, InventoryBalance,
    LedgerEntryId, LocationId, MovementType, PolicyId, SkuId, SourceDocType,
    StockLedgerEntry, Storefront, StorefrontId, TenantId,
};
use time::OffsetDateTime;

fn tenant() -> TenantId {
    TenantId::new()
}

fn storefront(t: TenantId, kind: ChannelKind) -> Storefront {
    Storefront {
        id: StorefrontId::new(),
        tenant_id: t,
        code: "SH".to_owned(),
        name: "Main Shopify".to_owned(),
        kind,
        pool_id: None,
        manage_stocks: true,
        default_location_id: LocationId::new(),
        credentials: ChannelCredentials(serde_json::Value::Null),
    }
}

fn balance_with(t: TenantId, sku: SkuId, on_hand: i64, available: i64) -> InventoryBalance {
    let mut b = InventoryBalance::zero(t, sku, LocationId::new());
    b.on_hand = on_hand;
    b.available = available;
    b
}

fn policy_for(
    t: TenantId,
    sf: &Storefront,
    sku: Option<SkuId>,
    mode: ChannelExposureMode,
    priority: i16,
) -> ChannelInventoryPolicy {
    ChannelInventoryPolicy {
        id: PolicyId::new(),
        tenant_id: t,
        storefront_id: sf.id,
        sku_id: sku,
        location_group_id: None,
        mode,
        priority,
        active_from: None,
        active_to: None,
    }
}

#[test]
fn no_policy_falls_back_to_sellable() {
    let t = tenant();
    let sku = SkuId::new();
    let sf = storefront(t, ChannelKind::Shopify);
    let bal = balance_with(t, sku, 10, 7);
    let d = compute_display_quantity(sku, &sf, &[&bal], &[], OffsetDateTime::now_utc());
    assert_eq!(d.qty, Some(7));
    assert!(matches!(d.mode_used, ChannelExposureMode::Sellable));
    assert!(d.policy_applied.is_none());
}

#[test]
fn physical_mode_exposes_on_hand_not_available() {
    let t = tenant();
    let sku = SkuId::new();
    let sf = storefront(t, ChannelKind::Shopify);
    let bal = balance_with(t, sku, 10, 4);
    let p = policy_for(t, &sf, Some(sku), ChannelExposureMode::Physical, 100);
    let d = compute_display_quantity(sku, &sf, &[&bal], &[&p], OffsetDateTime::now_utc());
    assert_eq!(d.qty, Some(10));
}

#[test]
fn adjusted_mode_subtracts_buffer_and_safety() {
    let t = tenant();
    let sku = SkuId::new();
    let sf = storefront(t, ChannelKind::Shopify);
    let bal = balance_with(t, sku, 50, 30);
    let p = policy_for(
        t,
        &sf,
        Some(sku),
        ChannelExposureMode::Adjusted { buffer: 5, safety_stock: 3 },
        100,
    );
    let d = compute_display_quantity(sku, &sf, &[&bal], &[&p], OffsetDateTime::now_utc());
    assert_eq!(d.qty, Some(22));
}

#[test]
fn adjusted_mode_floors_at_zero() {
    let t = tenant();
    let sku = SkuId::new();
    let sf = storefront(t, ChannelKind::Shopify);
    let bal = balance_with(t, sku, 5, 2);
    let p = policy_for(
        t,
        &sf,
        Some(sku),
        ChannelExposureMode::Adjusted { buffer: 5, safety_stock: 3 },
        100,
    );
    let d = compute_display_quantity(sku, &sf, &[&bal], &[&p], OffsetDateTime::now_utc());
    assert_eq!(d.qty, Some(0));
}

#[test]
fn capped_mode_caps_at_max() {
    let t = tenant();
    let sku = SkuId::new();
    let sf = storefront(t, ChannelKind::Shopify);
    let bal = balance_with(t, sku, 100, 80);
    let p = policy_for(t, &sf, Some(sku), ChannelExposureMode::Capped { max: 20 }, 100);
    let d = compute_display_quantity(sku, &sf, &[&bal], &[&p], OffsetDateTime::now_utc());
    assert_eq!(d.qty, Some(20));
}

#[test]
fn status_only_returns_1_if_any_available_else_0() {
    let t = tenant();
    let sku = SkuId::new();
    let sf = storefront(t, ChannelKind::Shopify);

    let bal_some = balance_with(t, sku, 10, 1);
    let bal_none = balance_with(t, sku, 10, 0);
    let p = policy_for(t, &sf, Some(sku), ChannelExposureMode::StatusOnly, 100);

    let d1 = compute_display_quantity(sku, &sf, &[&bal_some], &[&p], OffsetDateTime::now_utc());
    let d0 = compute_display_quantity(sku, &sf, &[&bal_none], &[&p], OffsetDateTime::now_utc());
    assert_eq!(d1.qty, Some(1));
    assert_eq!(d0.qty, Some(0));
}

#[test]
fn hidden_mode_skips_sync() {
    let t = tenant();
    let sku = SkuId::new();
    let sf = storefront(t, ChannelKind::Shopify);
    let bal = balance_with(t, sku, 100, 100);
    let p = policy_for(t, &sf, Some(sku), ChannelExposureMode::Hidden, 100);
    let d = compute_display_quantity(sku, &sf, &[&bal], &[&p], OffsetDateTime::now_utc());
    assert_eq!(d.qty, None);
    assert!(matches!(d.mode_used, ChannelExposureMode::Hidden));
}

#[test]
fn higher_priority_policy_wins() {
    let t = tenant();
    let sku = SkuId::new();
    let sf = storefront(t, ChannelKind::Shopify);
    let bal = balance_with(t, sku, 100, 80);
    let lo = policy_for(t, &sf, None, ChannelExposureMode::Sellable, 100);
    let hi = policy_for(t, &sf, Some(sku), ChannelExposureMode::Capped { max: 5 }, 200);
    let d = compute_display_quantity(
        sku,
        &sf,
        &[&bal],
        &[&lo, &hi],
        OffsetDateTime::now_utc(),
    );
    assert_eq!(d.qty, Some(5));
    assert_eq!(d.policy_applied, Some(hi.id));
}

#[test]
fn most_specific_policy_breaks_priority_tie() {
    let t = tenant();
    let sku = SkuId::new();
    let sf = storefront(t, ChannelKind::Shopify);
    let bal = balance_with(t, sku, 100, 50);
    // Same priority, but one matches the SKU exactly.
    let generic = policy_for(t, &sf, None, ChannelExposureMode::Physical, 100);
    let specific = policy_for(t, &sf, Some(sku), ChannelExposureMode::Capped { max: 7 }, 100);
    let d = compute_display_quantity(
        sku,
        &sf,
        &[&bal],
        &[&generic, &specific],
        OffsetDateTime::now_utc(),
    );
    assert_eq!(d.qty, Some(7));
}

#[test]
fn backorder_includes_incoming_capped_at_max() {
    let t = tenant();
    let sku = SkuId::new();
    let sf = storefront(t, ChannelKind::Shopify);
    let mut bal = balance_with(t, sku, 5, 5);
    bal.incoming = 20;
    let p = policy_for(
        t,
        &sf,
        Some(sku),
        ChannelExposureMode::Backorder { lead_days: 7, max_backorder: 15 },
        100,
    );
    let d = compute_display_quantity(sku, &sf, &[&bal], &[&p], OffsetDateTime::now_utc());
    assert_eq!(d.qty, Some(15));
}

#[test]
fn policy_for_other_storefront_is_ignored() {
    let t = tenant();
    let sku = SkuId::new();
    let sf_a = storefront(t, ChannelKind::Shopify);
    let mut sf_b = storefront(t, ChannelKind::Daraz);
    sf_b.code = "DZ".to_owned();
    let bal = balance_with(t, sku, 10, 5);
    let p = policy_for(t, &sf_b, Some(sku), ChannelExposureMode::Capped { max: 1 }, 200);
    let d = compute_display_quantity(sku, &sf_a, &[&bal], &[&p], OffsetDateTime::now_utc());
    assert_eq!(d.qty, Some(5));
    assert!(d.policy_applied.is_none());
}

#[test]
fn checkout_uses_balance_available_not_display_quantity() {
    // Demonstrates the design invariant: even if the display says X, the
    // available number on the balance is what reservation must check.
    let t = tenant();
    let sku = SkuId::new();
    let sf = storefront(t, ChannelKind::Shopify);
    let bal = balance_with(t, sku, 100, 10);
    let p = policy_for(t, &sf, Some(sku), ChannelExposureMode::Capped { max: 50 }, 100);
    let d = compute_display_quantity(sku, &sf, &[&bal], &[&p], OffsetDateTime::now_utc());
    // Customer sees up to 50; warehouse only has 10 available.
    assert_eq!(d.qty, Some(10));
    assert!(bal.available <= d.qty.unwrap());
}

#[test]
fn balance_apply_consistent_with_policy_purity() {
    // policy result is the same before and after a no-op rack.
    let t = tenant();
    let sku = SkuId::new();
    let sf = storefront(t, ChannelKind::Shopify);
    let mut bal = balance_with(t, sku, 10, 10);
    bal.tenant_id = t;
    bal.sku_id = sku;
    let p = policy_for(t, &sf, Some(sku), ChannelExposureMode::Sellable, 100);
    let now = OffsetDateTime::now_utc();
    let before = compute_display_quantity(sku, &sf, &[&bal], &[&p], now);
    let entry = StockLedgerEntry {
        id: LedgerEntryId::new(),
        tenant_id: t,
        occurred_at: now,
        recorded_at: now,
        sku_id: sku,
        location_id: bal.location_id,
        unit_id: None,
        batch_id: None,
        movement_type: MovementType::Rack,
        quantity: 5,
        from_state: None,
        to_state: None,
        source_doc_type: SourceDocType::Adjustment,
        source_doc_id: "rack".into(),
        reason_code: None,
        actor: ActorRef::system(),
        idempotency_key: None,
        correlation_id: CorrelationId::new(),
        note: None,
    };
    apply_to_balance(&mut bal, &entry).unwrap();
    let after = compute_display_quantity(sku, &sf, &[&bal], &[&p], now);
    assert_eq!(before.qty, after.qty);
}
