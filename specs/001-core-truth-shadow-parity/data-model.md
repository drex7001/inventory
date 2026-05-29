# Data Model: Core Truth + Shadow Parity

Status: Draft

## Principles

- Every inventory row belongs to a tenant.
- Ledger entries are immutable.
- Balances are projections.
- Quantities are integers in M1.
- `sellable` is derived, not independently edited.
- Snapshot and parity tables are read models for shadow verification.

## Tables

### tenants

Purpose: Inventory partition.

Columns:

- `id`: primary key.
- `code`: string, unique.
- `name`: string.
- `status`: string enum, `active` or `disabled`.
- `timestamps`.

Indexes:

- unique `code`.

### inventory_actors

Purpose: Identify who or what caused inventory writes.

Columns:

- `id`: primary key.
- `tenant_id`: foreign key.
- `user_id`: nullable foreign key to `users`.
- `type`: string enum, `user`, `system`, `integration`, `migration`.
- `external_ref`: nullable string.
- `name`: string.
- `active`: boolean.
- `timestamps`.

Indexes:

- `tenant_id`, `type`.
- unique `tenant_id`, `external_ref` where practical.

### skus

Purpose: Track sellable or counted product units.

Columns:

- `id`: primary key.
- `tenant_id`: foreign key.
- `sku_code`: string.
- `name`: string.
- `tracking_type`: string enum, `quantity`, `serial`, `batch`.
- `active`: boolean.
- `metadata`: nullable JSON.
- `timestamps`.

Indexes:

- unique `tenant_id`, `sku_code`.
- `tenant_id`, `active`.

### locations

Purpose: Track physical or virtual stock buckets.

Columns:

- `id`: primary key.
- `tenant_id`: foreign key.
- `location_code`: string.
- `name`: string.
- `type`: string enum, `warehouse`, `store`, `virtual`.
- `active`: boolean.
- `metadata`: nullable JSON.
- `timestamps`.

Indexes:

- unique `tenant_id`, `location_code`.
- `tenant_id`, `type`, `active`.

### stock_ledger_entries

Purpose: Append-only stock movement record.

Columns:

- `id`: primary key.
- `tenant_id`: foreign key.
- `sku_id`: foreign key.
- `location_id`: foreign key.
- `actor_id`: foreign key.
- `movement_type`: string enum.
- `quantity_delta`: signed integer.
- `resulting_on_hand`: integer.
- `source_type`: nullable string.
- `source_id`: nullable string.
- `reason_code`: nullable string.
- `idempotency_key`: string.
- `payload_hash`: string.
- `correlation_id`: nullable string.
- `occurred_at`: timestamp.
- `metadata`: nullable JSON.
- `created_at`: timestamp.
- `updated_at`: timestamp.

Indexes:

- unique `tenant_id`, `idempotency_key`.
- `tenant_id`, `sku_id`, `location_id`, `occurred_at`.
- `tenant_id`, `movement_type`.
- `tenant_id`, `source_type`, `source_id`.
- `tenant_id`, `correlation_id`.

Rules:

- `quantity_delta` cannot be zero.
- `resulting_on_hand` cannot be negative.
- Adjustment out, damage, loss, and correction movements require a reason code.
- Application code must not update or delete accepted entries.

### inventory_balances

Purpose: Current projected inventory state by tenant, SKU, and location.

Columns:

- `id`: primary key.
- `tenant_id`: foreign key.
- `sku_id`: foreign key.
- `location_id`: foreign key.
- `on_hand`: integer default 0.
- `reserved`: integer default 0.
- `committed`: integer default 0.
- `damaged`: integer default 0.
- `lost`: integer default 0.
- `safety_stock`: integer default 0.
- `last_ledger_entry_id`: nullable foreign key.
- `timestamps`.

Indexes:

- unique `tenant_id`, `sku_id`, `location_id`.
- `tenant_id`, `sku_id`.
- `tenant_id`, `location_id`.

Derived values:

```text
sellable = max(on_hand - reserved - committed - damaged - lost - safety_stock, 0)
```

Rules:

- M1 stock writes update `on_hand`.
- Reservation and committed writes are deferred to later milestones.
- Direct balance edits are not part of public APIs.

### legacy_stock_snapshots

Purpose: Header for imported legacy stock reference data.

Columns:

- `id`: primary key.
- `tenant_id`: foreign key.
- `source_name`: string.
- `source_table`: nullable string.
- `source_document`: nullable string.
- `status`: string enum, `pending`, `imported`, `failed`.
- `row_count`: integer default 0.
- `failed_count`: integer default 0.
- `imported_at`: timestamp.
- `metadata`: nullable JSON.
- `timestamps`.

Indexes:

- `tenant_id`, `imported_at`.
- `tenant_id`, `status`.

### legacy_stock_snapshot_lines

Purpose: Row-level legacy quantities for parity comparison.

Columns:

- `id`: primary key.
- `legacy_stock_snapshot_id`: foreign key.
- `tenant_id`: foreign key.
- `legacy_sku_code`: string.
- `legacy_location_code`: string.
- `sku_id`: nullable foreign key.
- `location_id`: nullable foreign key.
- `quantity`: integer.
- `status`: string enum, `mapped`, `unmapped`, `invalid`.
- `error_code`: nullable string.
- `error_message`: nullable text.
- `metadata`: nullable JSON.
- `timestamps`.

Indexes:

- `legacy_stock_snapshot_id`.
- `tenant_id`, `legacy_sku_code`, `legacy_location_code`.
- `tenant_id`, `sku_id`, `location_id`.

### inventory_drift_reports

Purpose: Header for a parity verification run.

Columns:

- `id`: primary key.
- `tenant_id`: foreign key.
- `legacy_stock_snapshot_id`: foreign key.
- `status`: string enum, `passed`, `failed`.
- `checked_count`: integer default 0.
- `drift_count`: integer default 0.
- `started_at`: timestamp.
- `finished_at`: nullable timestamp.
- `metadata`: nullable JSON.
- `timestamps`.

Indexes:

- `tenant_id`, `started_at`.
- `tenant_id`, `status`.

### inventory_drift_lines

Purpose: Row-level drift output.

Columns:

- `id`: primary key.
- `inventory_drift_report_id`: foreign key.
- `tenant_id`: foreign key.
- `sku_id`: nullable foreign key.
- `location_id`: nullable foreign key.
- `sku_code`: string.
- `location_code`: string.
- `legacy_quantity`: integer.
- `inventory_quantity`: integer.
- `delta`: signed integer.
- `classification`: string enum, `matched`, `quantity_drift`, `missing_in_inventory`, `missing_in_legacy`, `unmapped_reference`.
- `metadata`: nullable JSON.
- `timestamps`.

Indexes:

- `inventory_drift_report_id`.
- `tenant_id`, `sku_code`, `location_code`.
- `tenant_id`, `classification`.

## Domain Invariants

- For each `tenant_id`, `sku_id`, and `location_id`, `inventory_balances.on_hand` equals the sum of accepted ledger `quantity_delta` values.
- A ledger entry with the same `tenant_id` and `idempotency_key` is unique.
- A retry with the same payload hash is safe.
- A retry with a different payload hash is a conflict.
- Stock ledger corrections are additive entries.
- Snapshot imports never update ledger entries or balances.
- Parity reports never update ledger entries or balances.

## Deferred Model Areas

- Inventory units for serialized stock.
- Batch attributes and expiry dates.
- Reservations.
- Transfers.
- Channel/storefront policies.
- Outbox sync.
- Postgres RLS.
