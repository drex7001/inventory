# Milestone 006: Serial and Batch Tracking

Status: Draft
Created: 2026-05-29
Target application: Laravel 13 inventory service
Depends on: M001 (ledger/balance), M002 (reservations), M003 (transfers), M004 (channel policies), M005 (storefront sync)

## Objective

Activate the serial and batch tracking modes that have been modeled but unenforced since Milestone 001. Every inventory unit of a serialized SKU becomes an individually identified row with its own lifecycle state. Every unit of a batch-tracked SKU belongs to a batch with a shared expiry date and FEFO allocation policy. Quantity-tracked SKUs are unchanged.

This milestone makes unit identity and expiry first-class data, replacing the legacy practice of encoding stock states as ad-hoc string literals and losing the connection between a physical unit and its history.

## Source Context

The prior Rust design (`inventory-core`) defined `InventoryUnit`, `StockState`, `TrackingMode`, `MovementType`, and `apply_to_balance` with exhaustive handling of 13 stock states. The M001 decision "Model serial and batch tracking, enforce quantity behavior only" deferred this scope deliberately. M003 modeled `serial_number` on transfer item lines as an optional field but never validated that the referenced unit existed or was in a transferable state. This milestone closes both deferrals.

## Problem

The M001 balance model collapses all stock into integer quantities per `(tenant, sku, location)`. This is sufficient for commodity goods but loses critical information for high-value serialized stock (where did unit SN-12345 go, and who approved it?) and perishable batched goods (which batch expires first and must be picked before a newer one?). The legacy CodeIgniter system encoded stock states as ad-hoc string literals in `inventory.po_out_number` — values like `'MANUAL_SALE'`, `'LOST'` — compared with raw if-else chains across at least five models. There was no enforcement of valid transitions, no audit of which unit was damaged, and no mechanism to hold a unit in QC before it entered on-hand count. Serial and batch tracking fix all three problems.

## Outcome

At the end of this milestone:

- Every serialized SKU write references a specific `inventory_unit_id` in the ledger.
- Serial numbers are unique per tenant and SKU; duplicate attempts are rejected.
- Every batch-tracked SKU receipt creates or extends a `batch` record with expiry date.
- FEFO (First Expiry First Out) allocation selects which batch to pick from automatically.
- All 13 `StockState` values have defined transitions and map to balance fields.
- QC, damage, loss, rack, and return movements are enforceable through the ledger.
- Serialized transfers enforce that the unit being moved is `OnHand` (or `Reserved`) and transition it to `InTransfer`.
- POS and warehouse operators can scan a serial number and retrieve the current unit state.
- Balance projection activates the `picked`, `packaged`, `quality_control`, `returned_pending`, and `backordered` fields that were stubbed in M001.

## In Scope

- `inventory_units` table and Eloquent model.
- `batches` table and Eloquent model.
- Tracking-mode enforcement on receipt writes (serial requires unit row, batch requires batch row).
- FEFO/FIFO batch allocation service.
- Full `StockState` lifecycle and transition rules.
- Balance projection activation of all stubbed fields.
- Serialized transfer enforcement (unit must be owned by the from-location and OnHand/Reserved).
- New movement types: `QcPass`, `QcFail`, `MarkDamaged`, `MarkUndamaged`, `MarkLost`, `MarkFound`, `Rack`, `Unrack`.
- Reason-code requirements for `MarkDamaged` and `MarkLost`.
- Scan-by-serial API endpoint.
- SKU tracking-mode configuration endpoint.
- Unit CRUD and state-change endpoints.
- Batch CRUD and read endpoints.
- Extended error codes for serial and batch domain violations.
- Pest tests for every new acceptance criterion.

## Out of Scope

- Storefront display of per-unit or per-batch information.
- Barcode/label printing.
- Supplier recall management beyond standard damage/return movements.
- Full user role administration (remains M001 API key auth).
- Production-only Postgres RLS extensions.
- Milestone 007 production hardening and legacy cutover.

## Success Criteria

- `php artisan test` passes with database-backed serial and batch tests.
- `npm run build` passes after any asset changes.
- `vendor/bin/pint` reports clean formatting after implementation.
- A serialized receipt creates one `inventory_unit` row per unit received.
- Attempting to create a duplicate serial number returns `inventory.duplicate_serial`.
- A batch receipt creates or updates a `batch` row; FEFO selects the earliest-expiry batch when multiple batches exist for the same SKU.
- Every state transition is driven by a ledger movement; no direct state column writes bypass the ledger service.
- Serialized transfer rejects a unit that is not `OnHand` with `inventory.unit_wrong_state`.
- QC fail routes the unit to `Damaged` state and increments the balance `damaged` counter.
- Balance replay includes all 13 state buckets and matches stored projections.
- M007 can begin production hardening and cutover without altering serial or batch domain rules.

## Milestone Boundary

This milestone stops at enforced tracking semantics. Production cutover, legacy data migration of historical serial numbers, and extended warehouse management (wave picking, put-away strategies beyond FEFO) belong to Milestone 007 and beyond.
