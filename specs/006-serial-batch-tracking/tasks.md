# Tasks: Serial and Batch Tracking

Status: Draft
Spec: `spec.md`
Plan: `plan.md`

## Conventions

- `[P]` means the task can be done in parallel with other tasks in the same phase.
- Each implementation task should include or update tests unless explicitly marked as documentation.
- Do not modify M001–M005 spec files.
- Do not run pint or tests during spec-only phases.

## Phase 0: Planning Artifacts

- [ ] T001 Review `spec.md`, `plan.md`, `data-model.md`, and `contracts/api.md` for internal consistency before implementation begins.
- [ ] T002 Confirm that M001–M005 tests pass on the current branch before any M006 code is written.
- [ ] T003 Confirm that `inventory_balances` currently has `on_hand`, `reserved`, `committed`, `damaged`, `lost`, and `safety_stock` columns but not `picked`, `packaged`, `quality_control`, `returned_pending`, or `backordered`.

## Phase 1: Schema Migrations

- [ ] T004 Create migration `add_qc_routing_to_skus`: add `qc_routing` boolean column with default `false` to `skus`.
- [ ] T005 Create migration `create_batches_table`: `id`, `tenant_id`, `sku_id`, `batch_code`, `manufacture_date`, `expiry_date`, `received_qty`, `remaining_qty`, `timestamps`. Add indexes per `data-model.md`.
- [ ] T006 Create migration `create_inventory_units_table`: all columns per `data-model.md`. Use string `state` column (not a database enum) for SQLite portability.
- [ ] T007 Create migration `add_unit_batch_columns_to_ledger`: add nullable `unit_id` and `batch_id` to `stock_ledger_entries`.
- [ ] T008 Create migration `add_balance_state_fields`: add `picked`, `packaged`, `quality_control`, `returned_pending`, `backordered` (integer, default 0) to `inventory_balances`.
- [ ] T009 Run `php artisan migrate:fresh --seed` against SQLite and confirm zero errors.
- [ ] T010 Confirm all existing M001–M005 tests still pass after schema changes.

## Phase 2: Models, Enums, Factories

- [ ] T011 Add `App\Enums\Inventory\StockState` with all 13 values. Add `isTerminal()`, `isPhysicallyPresent()`, and `balanceField()` helper methods.
- [ ] T012 Add `App\Enums\Inventory\TrackingMode` enum (`quantity`, `serial`, `batch`) if not already present.
- [ ] T013 Add `App\Models\Inventory\Batch` Eloquent model with relationships to `Tenant`, `Sku`, and `StockLedgerEntry` collection.
- [ ] T014 Add `App\Models\Inventory\InventoryUnit` Eloquent model with relationships to `Tenant`, `Sku`, `Location`, and `Batch`.
- [ ] T015 Update `App\Models\Inventory\Sku` to add `qc_routing` fillable and cast.
- [ ] T016 Update `App\Models\Inventory\StockLedgerEntry` to add `unit_id` and `batch_id` fillable and nullable casts.
- [ ] T017 Update `App\Models\Inventory\InventoryBalance` to add `picked`, `packaged`, `quality_control`, `returned_pending`, `backordered` fillable and integer casts.
- [ ] T018 [P] Add `Database\Factories\Inventory\BatchFactory` covering batch with and without expiry.
- [ ] T019 [P] Add `Database\Factories\Inventory\InventoryUnitFactory` covering all 13 states.
- [ ] T020 Add relationship tests for `InventoryUnit` and `Batch` models.

## Phase 3: Tracking Mode Enforcement

- [ ] T021 Add `App\Services\Inventory\TrackingModeEnforcer` that validates a write payload against the SKU's `tracking_type`. Serial writes must have `serial_number`; batch writes must have `batch_code`.
- [ ] T022 Add unit tests for `TrackingModeEnforcer` covering quantity, serial required, batch required, and wrong tracking type supplied.
- [ ] T023 Add `App\Exceptions\Inventory\SerialRequiredException` with code `inventory.serial_required`.
- [ ] T024 Add `App\Exceptions\Inventory\BatchRequiredException` with code `inventory.batch_required`.
- [ ] T025 Add `App\Exceptions\Inventory\TrackingModeLockedException` with code `inventory.tracking_mode_locked`.
- [ ] T026 Extend `POST /api/inventory/receipts` request validation to conditionally require `serial_numbers[]` (serial SKUs) or `batch_code` + `expiry_date` (batch SKUs).
- [ ] T027 Add feature tests for receipt validation: serial SKU without serial number, batch SKU without batch code.

## Phase 4: Serial Receipt

- [ ] T028 Add `App\Services\Inventory\SerialReceiptService`. For each serial number: validate uniqueness (tenant + sku), create `inventory_unit` with state `QualityControl` or `OnHand` depending on `sku.qc_routing`, write one ledger entry with `unit_id`.
- [ ] T029 Add `App\Exceptions\Inventory\DuplicateSerialException` with code `inventory.duplicate_serial`.
- [ ] T030 [P] Add feature test: serial receipt creates one unit row per serial number.
- [ ] T031 [P] Add feature test: serial receipt with duplicate serial is rejected with `inventory.duplicate_serial`.
- [ ] T032 [P] Add feature test: serial receipt with `qc_routing = true` creates unit in `QualityControl` state.
- [ ] T033 [P] Add feature test: ledger entry for serial receipt has non-null `unit_id`.
- [ ] T034 Confirm balance `quality_control` increments on QC-routed receipt.

## Phase 5: Batch Receipt and FEFO

- [ ] T035 Add `App\Services\Inventory\BatchReceiptService`. Create or extend `batch` row; write ledger entry with `batch_id`; increment `batch.received_qty` and `batch.remaining_qty`.
- [ ] T036 Add `App\Services\Inventory\FefoAllocator` with `allocate(tenantId, skuId, quantity): Collection<BatchId>` that returns batches in FEFO order.
- [ ] T037 [P] Add unit test: `FefoAllocator` returns earliest expiry first.
- [ ] T038 [P] Add unit test: `FefoAllocator` tie-breaks by `batch_id` ASC when expiries match.
- [ ] T039 [P] Add unit test: `FefoAllocator` falls back to FIFO (created_at ASC) for null-expiry batches.
- [ ] T040 [P] Add feature test: batch receipt creates new batch row.
- [ ] T041 [P] Add feature test: batch receipt with existing batch code extends `received_qty`.
- [ ] T042 [P] Add feature test: batch receipt without batch code returns `inventory.batch_required`.
- [ ] T043 Add `App\Services\Inventory\BatchAllocationService` that uses `FefoAllocator` and rejects expired batches with `inventory.batch_expired`.
- [ ] T044 Add feature test: picking from expired batch returns `inventory.batch_expired`.

## Phase 6: Unit Lifecycle and State Machine

- [ ] T045 Add `App\Services\Inventory\UnitStateService` implementing the full transition table from `spec.md`. The service must: validate transition is permitted, write ledger entry, update `inventory_unit.state` (and `location_id` if needed), update balance projection.
- [ ] T046 Add `App\Exceptions\Inventory\InvalidStateTransitionException` with code `inventory.invalid_state_transition`, including `current_state` and `attempted_movement` in error details.
- [ ] T047 Add `App\Exceptions\Inventory\TerminalStateException` with code `inventory.unit_terminal_state`.
- [ ] T048 Add unit tests for every permitted transition in the state machine.
- [ ] T049 Add unit tests for every rejected transition (at minimum: sell a Damaged unit, ship a Lost unit, QcPass a Shipped unit).
- [ ] T050 [P] Add feature test: `qc_pass` transitions `QualityControl` → `OnHand`, decrements `quality_control`, increments `on_hand`.
- [ ] T051 [P] Add feature test: `qc_fail` transitions `QualityControl` → `Damaged`, decrements `quality_control`, increments `damaged`.
- [ ] T052 [P] Add feature test: `mark_damaged` requires reason code; transitions `OnHand` → `Damaged`.
- [ ] T053 [P] Add feature test: `mark_undamaged` transitions `Damaged` → `OnHand`.
- [ ] T054 [P] Add feature test: `mark_lost` requires reason code; transitions `OnHand` → `Lost`.
- [ ] T055 [P] Add feature test: `mark_found` transitions `Lost` → `OnHand`.
- [ ] T056 [P] Add feature test: `rack` updates `shelf_code`, no balance change.
- [ ] T057 [P] Add feature test: `unrack` clears `shelf_code`, no balance change.
- [ ] T058 Add feature test: any movement on a `Shipped` unit returns `inventory.unit_terminal_state`.
- [ ] T059 Add feature test: any movement on a `ReturnedToSupplier` unit returns `inventory.unit_terminal_state`.

## Phase 7: Returned Pending and Backorder

- [ ] T060 Add feature test: `customer_return_receipt` for a serial SKU transitions unit to `ReturnedPendingInspection`, increments `returned_pending`.
- [ ] T061 Add feature test: `qc_pass` from `ReturnedPendingInspection` transitions to `OnHand`, decrements `returned_pending`.
- [ ] T062 Add feature test: `qc_fail` from `ReturnedPendingInspection` transitions to `Damaged`, decrements `returned_pending`, increments `damaged`.
- [ ] T063 Add feature test: `backordered` movement increments `backordered` balance field.
- [ ] T064 Add feature test: `backorder_release` decrements `backordered`, increments `committed`.

## Phase 8: Balance Projection Activation

- [ ] T065 Extend `BalanceProjector::applyToBalance` to handle `picked`, `packaged`, `quality_control`, `returned_pending`, and `backordered` movement types per the projection table in `spec.md`.
- [ ] T066 Extend `SellableQuantity` service to subtract `picked`, `packaged`, `quality_control`, `returned_pending` from the sellable calculation.
- [ ] T067 Extend `ReplayVerifier` to include all 13 state fields in the replay comparison, not only `on_hand`.
- [ ] T068 Add full-lifecycle fixture test: exercise every movement type through a single fixture; assert every balance field is non-zero at some point and that replay produces zero mismatches.
- [ ] T069 Update `GET /api/inventory/balances` response to include `picked`, `packaged`, `quality_control`, `returned_pending`, and `backordered` fields.

## Phase 9: Serialized Transfer Enforcement

- [ ] T070 Extend transfer shipment service to validate: if a transfer item has a `unit_id`, the unit's `location_id` matches the `from_location_id`. Return `inventory.unit_wrong_location` if not.
- [ ] T071 Extend transfer shipment service to validate: unit `state` is `OnHand` or `Reserved`. Return `inventory.unit_wrong_state` if not.
- [ ] T072 On successful transfer shipment: transition unit to `InTransfer`; keep `location_id` as from-location.
- [ ] T073 On successful transfer receipt: transition unit to `OnHand`; update `location_id` to destination.
- [ ] T074 Add `App\Exceptions\Inventory\UnitWrongLocationException` with code `inventory.unit_wrong_location`.
- [ ] T075 Add `App\Exceptions\Inventory\UnitWrongStateException` with code `inventory.unit_wrong_state`.
- [ ] T076 Add feature test: transfer shipment with unit in `Damaged` state is rejected.
- [ ] T077 Add feature test: transfer shipment with unit at wrong location is rejected.
- [ ] T078 Add feature test: successful serial transfer — unit transitions to `InTransfer` on shipment, `OnHand` at destination on receipt.

## Phase 10: API Endpoints

- [ ] T079 Add `GET /api/inventory/units` with filters: `sku_code`, `location_code`, `state`, `serial_number`, `page`, `per_page`.
- [ ] T080 Add `GET /api/inventory/units/{id}` returning full unit record.
- [ ] T081 Add `GET /api/inventory/units/scan?serial={serial}` returning unit + `available` boolean.
- [ ] T082 Add `POST /api/inventory/units/{id}/movements` accepting movement type, reason code, and optional payload.
- [ ] T083 Add `GET /api/inventory/batches` with filters: `sku_code`, `expiry_before`, `expiry_after`, `page`, `per_page`.
- [ ] T084 Add `GET /api/inventory/batches/{id}` returning full batch record including `remaining_qty`.
- [ ] T085 Add `POST /api/inventory/batches` for creating a batch ahead of receipt.
- [ ] T086 Add `PATCH /api/inventory/skus/{id}/tracking` for changing tracking mode (validated: no ledger history).
- [ ] T087 Add request validation for each new endpoint.
- [ ] T088 [P] Add feature test: `GET /api/inventory/units` pagination and state filter.
- [ ] T089 [P] Add feature test: `GET /api/inventory/units/scan` found, not found.
- [ ] T090 [P] Add feature test: `PATCH /api/inventory/skus/{id}/tracking` — success for no-history SKU, reject for locked SKU.
- [ ] T091 Add feature test: scan returns `available: false` for unit in `QualityControl` state.

## Phase 11: Outbox Events

- [ ] T092 Extend outbox emission in `UnitStateService` to write a unit-state-change event to `inventory_outbox` on every non-trivial state transition.
- [ ] T093 Add feature test: state change produces outbox row with correct `event_type` and `payload`.

## Phase 12: Hardening and Documentation

- [ ] T094 Ensure all new feature tests use `RefreshDatabase`.
- [ ] T095 Ensure all error codes emitted in M006 are documented in `contracts/api.md`.
- [ ] T096 Run `vendor/bin/pint` and commit formatting changes.
- [ ] T097 Run `php artisan test` — all tests pass.
- [ ] T098 Run `npm run build` if frontend or Vite config changed.
- [ ] T099 Review route list: confirm only intended M006 routes were added.
- [ ] T100 Review migrations: confirm all nullable/default additions are backward-safe for existing rows.
- [ ] T101 Review test coverage: confirm every acceptance criterion in `spec.md` has at least one test.
- [ ] T102 Update this task list with completed status before starting Milestone 007.

## Suggested Implementation Order

1. Complete Phase 0 and Phase 1 (schema) first. No behavior is testable without the schema.
2. Complete Phase 2 (models/enums) before any service work.
3. Implement Phases 3–5 (tracking enforcement, serial receipt, batch/FEFO) in order — serial receipt depends on the enforcer, batch allocation depends on batch receipt.
4. Implement Phase 6 (state machine) before Phase 9 (transfer enforcement), because the transfer service uses `UnitStateService`.
5. Implement Phase 7 (returned pending, backorder) and Phase 8 (balance projection) together — they are tightly coupled.
6. Implement Phase 10 (API) last, after all services are tested directly.
7. Complete Phase 11 (outbox) and Phase 12 (hardening) before declaring M006 done.
