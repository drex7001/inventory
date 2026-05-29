# Data Model: Serial and Batch Tracking

Status: Draft

## Principles

- Every unit and batch row belongs to a tenant.
- Unit state is a projection of the ledger; the ledger entry is written first.
- Unit `state` and `location_id` columns are mutable projections, not source of truth.
- Batch `remaining_qty` is a denormalized counter maintained alongside `inventory_balances`; it can be rebuilt from the ledger.
- Terminal states (`Shipped`, `ReturnedToSupplier`) are enforced in the service layer; no movement may transition out of them.
- Migrations remain SQLite-portable; Postgres-specific enum types and RLS are guarded or deferred.

## Schema Changes to Existing Tables

### skus (extended)

New column:

- `qc_routing`: boolean, default `false`. When true, receipts for this SKU route units to `QualityControl` state instead of `OnHand`. Applies to serial and batch SKUs.

Constraint added:

- No migration allows changing `tracking_type` if any `stock_ledger_entry` references the SKU. This is enforced at the service layer, not by a database constraint, to remain SQLite-portable.

### stock_ledger_entries (extended)

New columns:

- `unit_id`: nullable, foreign key to `inventory_units.id`. Present for all serial-tracked movements.
- `batch_id`: nullable, foreign key to `batches.id`. Present for all batch-tracked movements.

Index added:

- `tenant_id`, `unit_id` — supports unit history queries.
- `tenant_id`, `batch_id` — supports batch history queries.

### inventory_balances (extended)

New columns to activate stubbed balance fields:

- `picked`: integer, default 0.
- `packaged`: integer, default 0.
- `quality_control`: integer, default 0.
- `returned_pending`: integer, default 0.
- `backordered`: integer, default 0.

Note: These columns were deferred from M001. Adding them here as new columns in a migration preserves backward compatibility for existing balance rows (they will default to 0).

Revised `sellable` derivation:

```
sellable = max(
  on_hand
  - reserved
  - committed
  - picked
  - packaged
  - quality_control
  - returned_pending
  - damaged
  - lost
  - safety_stock,
  0
)
```

## New Tables

### batches

Purpose: One row per batch lot for batch-tracked SKUs.

Columns:

- `id`: primary key (ULID string for SQLite portability).
- `tenant_id`: foreign key to `tenants.id`.
- `sku_id`: foreign key to `skus.id`.
- `batch_code`: string, not null.
- `manufacture_date`: nullable date.
- `expiry_date`: nullable date. Null means the batch does not expire.
- `received_qty`: integer default 0. Total quantity ever received into this batch.
- `remaining_qty`: integer default 0. Denormalized; maintained by `BalanceProjector`.
- `timestamps`.

Indexes:

- unique `tenant_id`, `sku_id`, `batch_code`.
- `tenant_id`, `sku_id`, `expiry_date` — supports FEFO ordering.
- `tenant_id`, `sku_id` — supports batch list queries.

Rules:

- `expiry_date` may be null for non-expiring goods.
- When `expiry_date` is not null and is in the past, pick and sale movements are rejected by the service layer.
- FEFO ordering: `ORDER BY expiry_date ASC NULLS LAST, created_at ASC`.
- `remaining_qty` may not go negative; the service layer rejects movements that would do so.

### inventory_units

Purpose: One row per physical serialized unit.

Columns:

- `id`: primary key (ULID string for SQLite portability).
- `tenant_id`: foreign key to `tenants.id`.
- `sku_id`: foreign key to `skus.id`.
- `location_id`: foreign key to `locations.id`. Updated on every location-changing movement.
- `state`: string enum (see StockState values below). Updated on every state-changing movement.
- `batch_id`: nullable foreign key to `batches.id`. Immutable after creation.
- `serial_number`: nullable string. Required for serial-tracked SKUs.
- `expiry`: nullable date. Per-unit expiry, distinct from batch expiry; relevant when a serial unit belongs to a batch.
- `purchasing_price`: nullable decimal(18,4).
- `received_at`: timestamp, not null.
- `shelf_code`: nullable string. Updated by `Rack`/`Unrack` movements.
- `updated_at`: timestamp.

Indexes:

- unique `tenant_id`, `sku_id`, `serial_number` (where `serial_number` is not null). DEFERRABLE for bulk inserts.
- `tenant_id`, `sku_id`, `location_id`, `state` — supports warehouse queries by state bucket.
- `tenant_id`, `serial_number` — supports scan-by-serial (partial index where `serial_number IS NOT NULL`).
- `tenant_id`, `sku_id`, `state` — supports balance field verification.

Rules:

- `serial_number` is required when the SKU's `tracking_type` is `serial`.
- `batch_id` is populated when the SKU's `tracking_type` is `batch` or when a serialized unit belongs to a batch.
- `state` must be one of the 13 `StockState` values.
- `state` transitions are only written by the `UnitStateService` after the ledger entry is accepted.
- `Shipped` and `ReturnedToSupplier` are terminal; the service rejects further transitions.
- `location_id` is updated to the destination on `TransferReceipt`; it remains the source on `TransferShipment` with `state = InTransfer`.

## StockState Enum Values

The 13 valid values of `inventory_units.state`, with their balance field mapping:

| State | Balance field | `is_physically_present` |
|---|---|---|
| `on_hand` | `on_hand` | yes |
| `committed` | `committed` | yes |
| `reserved` | `reserved` | yes |
| `picked` | `picked` | yes |
| `packaged` | `packaged` | yes |
| `in_transfer` | `in_transfer` | yes |
| `quality_control` | `quality_control` | yes |
| `damaged` | `damaged` | yes |
| `lost` | `lost` | no |
| `returned_pending_inspection` | `returned_pending` | yes |
| `backordered` | `backordered` | no (demand, not physical) |
| `shipped` | — (terminal) | no |
| `returned_to_supplier` | — (terminal) | no |

`on_hand` in `inventory_balances` is the sum of quantities across all physically-present states.

## Domain Invariants

- For each `(tenant_id, sku_id, location_id)`, the count of `inventory_unit` rows in state `on_hand` matches `inventory_balances.on_hand` for serial-tracked SKUs (modulo the same being true per state for each other state field).
- For batch-tracked SKUs, `batches.remaining_qty` matches the sum of `quantity_delta` for accepted ledger entries referencing that `batch_id`.
- `inventory_unit.serial_number` is unique within `(tenant_id, sku_id)` for non-null values.
- No `inventory_unit.state` is `Shipped` or `ReturnedToSupplier` while also appearing in any balance field count.
- Every accepted ledger entry for a serial-tracked SKU has a non-null `unit_id`.
- Every accepted ledger entry for a batch-tracked SKU has a non-null `batch_id`.
- `stock_ledger_entries` entries are immutable; no `unit_id` or `batch_id` may be changed after creation.

## Deferred Model Areas

- Postgres-specific enum types for `state` and `tracking_type` columns (guarded; SQLite uses string columns).
- Postgres RLS on `inventory_units` and `batches` tables (deferred to M007 production hardening).
- COGS and cost accounting using `inventory_units.purchasing_price`.
- Warehouse zones and put-away strategies beyond shelf code.
- Supplier recall tables referencing specific `unit_id` sets.
- Cycle count worksheets that snapshot unit states for physical count comparison.
