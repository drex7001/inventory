# Implementation Plan: Serial and Batch Tracking

Status: Draft
Spec: `spec.md`
Milestone: `milestone.md`

## Summary

Extend the existing Laravel inventory domain layer to enforce serial and batch tracking modes. The implementation builds on the stable M001 ledger, M002 reservations, M003 transfers, and M005 outbox. No new framework abstractions are introduced; the work is additive schema, new service classes, extended projection rules, and new API endpoints.

## Technical Context

- Runtime: PHP 8.3.
- Framework: Laravel 13.
- Test runner: Pest 4 with `RefreshDatabase`.
- Database posture: existing M001–M005 migrations; tests use SQLite in memory.
- Auth posture: M001 internal API key; no changes needed.
- Existing `tracking_type` column on `skus` is already `quantity|serial|batch`; behavior enforcement is the gap.

## Constitution Gates

The implementation must satisfy these gates before work moves to Milestone 007:

- Every serial-tracked ledger entry has a non-null `unit_id`.
- Every batch-tracked ledger entry has a non-null `batch_id`.
- No unit's `state` column changes without a corresponding ledger entry being written first.
- Terminal states `Shipped` and `ReturnedToSupplier` are enforced; no movement may escape them.
- FEFO batch allocation is the default; no pick or sale bypasses it for batch SKUs.
- Balance replay covers all 13 state fields; zero fields remain permanently zero in a full-lifecycle fixture.
- Duplicate serial numbers within the same tenant/SKU are rejected before any write.
- Expired batch picks and sales are rejected before any write.

## Proposed Structure Additions

```text
app/
  Enums/Inventory/
    StockState.php                  (new)
  Http/Controllers/Api/Inventory/
    UnitController.php              (new)
    BatchController.php             (new)
    UnitScanController.php          (new)
    UnitMovementController.php      (new)
  Http/Requests/Inventory/
    SerialReceiptRequest.php        (new)
    BatchReceiptRequest.php         (new)
    UnitMovementRequest.php         (new)
    BatchRequest.php                (new)
  Models/Inventory/
    InventoryUnit.php               (new)
    Batch.php                       (new)
  Services/Inventory/
    UnitStateService.php            (new)
    BatchAllocationService.php      (new)
    FefoAllocator.php               (new)
    SerialReceiptService.php        (new)
    BatchReceiptService.php         (new)
    TrackingModeEnforcer.php        (new)
database/
  factories/Inventory/
    InventoryUnitFactory.php        (new)
    BatchFactory.php                (new)
  migrations/
    xxxx_add_unit_batch_columns_to_ledger.php   (new)
    xxxx_add_balance_state_fields.php           (new)
    xxxx_add_qc_routing_to_skus.php             (new)
    xxxx_create_batches_table.php               (new)
    xxxx_create_inventory_units_table.php       (new)
tests/
  Feature/Inventory/
    SerialReceiptTest.php           (new)
    BatchReceiptTest.php            (new)
    UnitLifecycleTest.php           (new)
    UnitScanTest.php                (new)
    FefoAllocationTest.php          (new)
    SerialTransferTest.php          (new)
    BalanceProjectionFullStateTest.php (new)
    ReturnedPendingTest.php         (new)
  Unit/Inventory/
    StockStateTransitionTest.php    (new)
    FefoAllocatorTest.php           (new)
    UnitStateMachineTest.php        (new)
```

## API Routing Plan

All new endpoints under the existing `/api/inventory` group:

- `GET    /api/inventory/units`
- `GET    /api/inventory/units/{id}`
- `GET    /api/inventory/units/scan`
- `POST   /api/inventory/units/{id}/movements`
- `GET    /api/inventory/batches`
- `GET    /api/inventory/batches/{id}`
- `POST   /api/inventory/batches`
- `PATCH  /api/inventory/skus/{id}/tracking`

Extend existing endpoints:

- `POST /api/inventory/receipts` — accept `serial_numbers[]` for serial SKUs; accept `batch_code` + `expiry_date` for batch SKUs.

## Database Plan

Five migrations, in order:

1. `add_qc_routing_to_skus` — add `qc_routing` boolean column.
2. `create_batches_table` — new `batches` table.
3. `create_inventory_units_table` — new `inventory_units` table.
4. `add_unit_batch_columns_to_ledger` — add `unit_id` and `batch_id` columns to `stock_ledger_entries`.
5. `add_balance_state_fields` — add `picked`, `packaged`, `quality_control`, `returned_pending`, `backordered` columns to `inventory_balances`.

All migrations use `string` columns (not database-specific enums) for SQLite portability.

## Domain Services

- `TrackingModeEnforcer`: validates that a write's supplied unit/batch data matches the SKU's `tracking_type`; rejects mismatches before any ledger write.
- `SerialReceiptService`: creates `inventory_unit` rows, resolves QC routing, and delegates to `LedgerWriter` with `unit_id` populated.
- `BatchReceiptService`: creates or extends `batch` rows and delegates to `LedgerWriter` with `batch_id` populated.
- `UnitStateService`: validates the requested state transition, writes the ledger entry, and then updates `inventory_unit.state` and `location_id`. This is the only service allowed to write the `state` column.
- `FefoAllocator`: given a `sku_id` and `tenant_id`, returns the ordered list of `batch_id` values for allocation, sorted by `expiry_date ASC NULLS LAST, created_at ASC`.
- `BatchAllocationService`: uses `FefoAllocator` to select the batch for a pick or sale, checks expiry, and returns the selected `batch_id`.

Extended services:

- `BalanceProjector` — extend `applyToBalance` to handle `picked`, `packaged`, `quality_control`, `returned_pending`, and `backordered` deltas, and to update `batches.remaining_qty`.
- `LedgerWriter` — accept optional `unit_id` and `batch_id` in the write payload.
- `ReplayVerifier` — extend to verify all 13 balance fields, not just `on_hand`.

## New Movement Types

Add to the existing movement type enum:

- `qc_pass`
- `qc_fail`
- `mark_damaged`
- `mark_undamaged`
- `mark_lost`
- `mark_found`
- `rack`
- `unrack`
- `pick` (transitions `OnHand`/`Committed` → `Picked`)
- `pack` (transitions `Picked` → `Packaged`)
- `backordered`
- `backorder_release`
- `customer_return_receipt` (transitions unit to `ReturnedPendingInspection`)

Existing movement types that gain new behavior in M006:

- `receipt` — now creates unit/batch rows depending on tracking mode.
- `transfer_shipment` — now validates and transitions unit to `InTransfer`.
- `transfer_receipt` — now updates unit `location_id` and transitions to `OnHand`.
- `pos_sale` — now validates unit is `OnHand`; transitions to `Shipped`.
- `sale_shipment` — now validates unit is `Packaged` or `Committed`; transitions to `Shipped`.

## Phases

### Phase 0: Planning Artifacts

Review spec, data model, research, and contracts for consistency before implementation.

### Phase 1: Schema

Add five migrations. Run `php artisan migrate:fresh --seed` against SQLite. Confirm no existing tests break.

### Phase 2: Models and Enums

Add `InventoryUnit` and `Batch` Eloquent models, `StockState` enum, factories, and update `Sku` model with `qc_routing`.

### Phase 3: Tracking Mode Enforcement

Implement `TrackingModeEnforcer`. Extend `POST /api/inventory/receipts` to enforce serial/batch requirements. Cover with feature tests.

### Phase 4: Serial Receipt

Implement `SerialReceiptService`. Unit and feature tests covering duplicate serial, QC routing, and single-unit audit trail.

### Phase 5: Batch Receipt and FEFO

Implement `BatchReceiptService` and `FefoAllocator`. Unit tests for FEFO ordering across multiple batches, same expiry tie-breaking, and null expiry fallback.

### Phase 6: Unit Lifecycle and State Machine

Implement `UnitStateService` with full transition table. Feature tests for every permitted transition and rejection of every forbidden transition.

### Phase 7: Balance Projection Activation

Extend `BalanceProjector` to handle all newly-active fields. Extend `ReplayVerifier` to verify all fields. Run full-lifecycle fixture test proving zero fields remain permanently zero.

### Phase 8: Serialized Transfer Enforcement

Extend transfer shipment and receipt to validate and update unit state and location. Feature tests using M003 transfer fixtures.

### Phase 9: API Endpoints

Add `UnitController`, `BatchController`, `UnitScanController`, and `UnitMovementController`. Add PATCH tracking mode endpoint. Cover with feature tests.

### Phase 10: Outbox Events

Extend `inventory_outbox` emission to include unit state-change events per FR-021.

### Phase 11: Hardening

Run `vendor/bin/pint`, `php artisan test`, `npm run build`. Review every M006 acceptance criterion against test coverage.

## Testing Plan

- Unit tests for `StockState` enum transitions (no HTTP).
- Unit tests for `FefoAllocator` ordering (no HTTP).
- Unit tests for `TrackingModeEnforcer` validation rules (no HTTP).
- Feature tests for serial receipt: success, duplicate serial, missing serial, QC routing.
- Feature tests for batch receipt: success, new batch, existing batch extension, missing batch code, past expiry.
- Feature tests for unit lifecycle: every permitted state transition, every rejected transition, terminal state enforcement.
- Feature tests for scan-by-serial: found, not found, wrong tenant.
- Feature tests for FEFO allocation: earliest expiry picked first, same-expiry tie-break, null expiry fallback.
- Feature tests for serialized transfer: unit validated, state transitions on shipment and receipt.
- Feature tests for returned-pending inspection: receive → returned_pending → qc_pass → on_hand and → qc_fail → damaged.
- Feature tests for balance field activation: full-lifecycle fixture exercises all 13 fields.
- Command tests for replay verification with all 13 fields populated.

## Verification Commands

Run after implementation:

```bash
vendor/bin/pint
php artisan test
npm run build
```

If migrations changed:

```bash
php artisan migrate:fresh --seed
php artisan test
```

## Risks and Mitigations

- Risk: Adding `unit_id` and `batch_id` to existing `stock_ledger_entries` rows is a nullable column addition that is safe but requires all existing read queries to handle null values.
  Mitigation: Make both columns nullable; document that null means quantity-tracked movement in existing ledger entries.

- Risk: Extending `BalanceProjector` to handle new fields could introduce regressions in M001–M005 balance behavior.
  Mitigation: Run the full M001–M005 test suite unchanged before writing new M006 tests. Add M006 tests in a separate phase.

- Risk: FEFO ordering depends on `expiry_date` being populated correctly at receipt time. Missing or wrong dates would silently produce wrong allocation.
  Mitigation: Validate `expiry_date` format at the API layer; require non-null expiry for batch SKUs that have `has_expiry = true`.

- Risk: SQLite does not support partial indexes with the same syntax as Postgres.
  Mitigation: Use conditional index guards compatible with Laravel's schema builder; defer any Postgres-only optimizations to M007.

## Exit Review

M006 is complete when:

- All tasks in `tasks.md` are complete.
- Full-lifecycle fixture exercises all 13 balance fields.
- Replay verification proves all fields are rebuildable.
- FEFO allocation test confirms batch selection order.
- Serialized transfer tests confirm unit location and state changes.
- M007 production hardening and cutover can begin without altering M006 serial/batch domain rules.
