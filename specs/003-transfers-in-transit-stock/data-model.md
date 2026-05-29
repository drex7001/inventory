# Data Model: Transfers + In-Transit Stock

Status: Draft

## Principles

- Every inventory row belongs to a tenant.
- The transfer header holds only workflow state; the ledger holds the truth.
- `inventory_balances.in_transfer` and `incoming` are projections, rebuildable from ledger entries.
- Transfer state is a named string enum, not a raw integer.
- Item lines are planned quantities; ledger effects begin at ship time, not add-items time.
- Migrations must be portable for SQLite tests.

## New Tables

### inventory_transfers

Purpose: Transfer header — workflow state and back-references to the shipment and receipt ledger entries.

Columns:

- `id`: primary key (UUID recommended; ULID or auto-increment acceptable for SQLite tests).
- `tenant_id`: foreign key → `tenants.id`, not null.
- `from_location_id`: foreign key → `locations.id`, not null.
- `to_location_id`: foreign key → `locations.id`, not null.
- `actor_id`: foreign key → `inventory_actors.id`, not null.
- `state`: string enum (`pending`, `processing`, `in_transit`, `completed`, `cancelled`), not null, default `pending`.
- `correlation_id`: string, not null. Minted at creation; shared across all ledger entries for this transfer including cancellation reversals.
- `description`: nullable text.
- `idempotency_key`: string, not null.
- `payload_hash`: string, not null.
- `shipment_entry_id`: nullable foreign key → `stock_ledger_entries.id`. Set when state enters `in_transit`.
- `receipt_entry_id`: nullable foreign key → `stock_ledger_entries.id`. Set when state enters `completed`.
- `shipped_at`: nullable timestamp UTC.
- `received_at`: nullable timestamp UTC.
- `cancelled_at`: nullable timestamp UTC.
- `cancel_reason`: nullable text.
- `created_at`: timestamp UTC, not null.
- `updated_at`: timestamp UTC, not null.

Constraints:

- `from_location_id <> to_location_id` (CHECK constraint).
- `in_transit` and `completed` states require `shipment_entry_id` to be non-null.
- `completed` state requires `receipt_entry_id` to be non-null.

Indexes:

- unique `tenant_id`, `idempotency_key`.
- `tenant_id`, `state` (partial on open states: `pending`, `processing`, `in_transit` — guard with database driver check for SQLite).
- `tenant_id`, `from_location_id`, `to_location_id`.
- `tenant_id`, `correlation_id`.

### inventory_transfer_items

Purpose: Planned line items for a transfer. No ledger effect until the transfer is shipped.

Columns:

- `id`: primary key.
- `transfer_id`: foreign key → `inventory_transfers.id`, cascade delete, not null.
- `sku_id`: foreign key → `skus.id`, not null.
- `qty`: integer, not null. CHECK `qty > 0`.
- `serial_number`: nullable string. Stored for serialized SKUs now; enforcement deferred to Milestone 006.
- `added_at`: timestamp UTC, not null.

Constraints:

- `qty > 0` (CHECK constraint).

Indexes:

- `transfer_id`.
- `transfer_id`, `sku_id`.

## Modified Tables

### inventory_balances

Add two columns (additive migration, consistent with M002 approach):

- `in_transfer`: integer, not null, default 0. Quantity that has been shipped from this location and is not yet received or cancelled. Tracks outbound in-transit stock at the origin.
- `incoming`: integer, not null, default 0. Quantity on open inbound transfers in `in_transit` state targeting this location. Decremented when the transfer closes.

Updated `sellable` derivation (for reference; sellable is calculated in application code):

```text
sellable = max(on_hand - reserved - committed - damaged - lost - safety_stock, 0)
```

`in_transfer` and `incoming` are informational balance fields; they do not participate in the `sellable` calculation directly. Storefront allocation rules that consider `incoming` are introduced in Milestone 004.

## Movement Types Added to stock_ledger_entries

The `movement_type` column (string enum in application code) gains two new values:

- `transfer_shipment`: written at origin when a transfer transitions Processing → InTransit. `quantity_delta` is negative (stock leaves origin on_hand). `in_transfer` at origin increases.
- `transfer_receipt`: written at destination when a transfer transitions InTransit → Completed. `quantity_delta` is positive (stock arrives at destination on_hand). Also written at origin with a positive `quantity_delta` as a compensating entry when a transfer is cancelled from InTransit.

Existing `adjust_out` movement type is reused for discrepancy lines at the destination, with `reason_code = TRANSFER_DISCREPANCY` and `correlation_id` matching the transfer.

## Domain Invariants

- For every `inventory_transfers` row in state `in_transit`: `origin inventory_balances.in_transfer` >= the sum of that transfer's item quantities.
- For every `inventory_transfers` row in state `in_transit`: `destination inventory_balances.incoming` >= the sum of that transfer's item quantities.
- After `completed`: origin `in_transfer` has been decremented by the receipt at origin (or by the matching receipt entry projecting through `BalanceProjector`).
- After `cancelled` from InTransit: a compensating `transfer_receipt` at origin shares the same `correlation_id` as the original `transfer_shipment`.
- A `transfer_receipt` or `adjust_out` with `TRANSFER_DISCREPANCY` that would make destination `on_hand` negative is rejected.
- `inventory_transfer_items.qty` is always > 0.
- `inventory_transfers.from_location_id <> to_location_id`.
- Both locations belong to the same tenant as the transfer.

## Deferred Model Areas

- `inventory_units` linkage on transfer items (serialized unit enforcement, Milestone 006).
- Batch attributes on transfer item lines (Milestone 006).
- Multi-leg transfer chains.
- Partial shipment (ship a subset of planned items).
- Postgres RLS policies on `inventory_transfers` and `inventory_transfer_items`.
