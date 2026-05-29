# Data Model: Storefront Sync Outbox

Status: Draft

## Principles

- Outbox rows are the durable link between a committed ledger write and a channel API call.
- Every row carries the ledger entry id and correlation id so it can be traced back to the business event that caused it.
- Exactly one of `delta` or `absolute_qty` is non-null per row (the `chk_outbox_payload` constraint enforces this).
- Status transitions are one-way except for the manual retry reset: `pending → in_flight → sent | failed | dead | superseded`.
- Response rows are immutable append-only records; never updated.
- Reconciliation tables are read models analogous to M001 drift reports.

## Tables

### inventory_outbox

Purpose: Pending or completed outbound sync events, one row per qualifying (ledger entry, storefront) pair.

Columns:

- `id`: primary key (bigint auto-increment).
- `tenant_id`: foreign key to `tenants`.
- `storefront_id`: foreign key to `storefronts`.
- `sku_id`: foreign key to `skus`.
- `delta`: nullable signed integer. Non-null for Adjust operations. The signed display-quantity change computed at emit time.
- `absolute_qty`: nullable integer. Non-null for Set operations (reconciliation repairs and explicit repair emits).
- `request_id`: UUID, not null. Passed to the channel as the idempotency key for the API call.
- `available_after`: timestamp, default now(). Row is not claimable before this time. Advanced on backoff.
- `attempts`: integer, default 0. Incremented on each dispatch attempt.
- `locked_by`: nullable string. Worker instance identifier holding the lease.
- `locked_until`: nullable timestamp. Lease expiry. Null means unlocked.
- `status`: string enum, not null. One of `pending`, `in_flight`, `sent`, `failed`, `dead`, `superseded`.
- `last_error`: nullable text. The error message from the most recent failed attempt.
- `correlation_id`: UUID, not null. Inherited from the ledger entry's correlation_id.
- `ledger_entry_id`: foreign key to `stock_ledger_entries`, not null.
- `created_at`, `updated_at`: timestamps.

Constraints:

- `chk_outbox_payload`: `(delta IS NOT NULL) OR (absolute_qty IS NOT NULL)`. Exactly one must be non-null.

Indexes:

- `ix_outbox_claim`: `(storefront_id, available_after)` WHERE `status = 'pending'`. Partial index is Postgres-specific; SQLite will use a plain index on the same columns without the WHERE clause. Document this divergence.
- `ix_outbox_ledger`: `(ledger_entry_id)` — trace from ledger to outbox rows.
- `(tenant_id, status)` — tenant-scoped status filtering for the API.
- `(tenant_id, storefront_id, sku_id, created_at)` — ordering guarantee for drain worker.

Status transition rules:

- `pending` → `in_flight` (worker claims with lease).
- `in_flight` → `sent` (successful dispatch).
- `in_flight` → `failed` (transient error; backoff applied; lease released).
- `failed` → `pending` (backoff window elapsed; reclaimed by worker).
- `in_flight` → `dead` (attempts reached ceiling, or `NotConfiguredException`).
- `failed` → `dead` (manual dead-letter forced by operator — not in this spec, but the state machine allows it).
- `dead` → `pending` (manual retry via API; attempts reset to 0).
- `pending` → `superseded` (a later `absolute_qty` row for the same `(storefront_id, sku_id)` supersedes older pending delta rows).

### outbox_responses

Purpose: Immutable record of every dispatch attempt for an outbox row.

Columns:

- `id`: primary key (bigint auto-increment).
- `outbox_id`: foreign key to `inventory_outbox`, not null. Cascade delete.
- `received_at`: timestamp, default now().
- `channel_doc_id`: nullable text. Channel-side document identifier (e.g., Shopify `inventoryAdjustmentGroup.id`).
- `http_status`: nullable integer. Raw HTTP response status.
- `body`: nullable JSON. Raw channel response body. Sanitised to remove credential echoes before storage.
- `created_at`: timestamp.

Indexes:

- `(outbox_id)` — load all responses for a row.

Rules:

- Application code must not update or delete response rows.
- A response row is written after every dispatch attempt, including failures.

### reconciliation_runs

Purpose: Header for one execution of the reconciliation job against a storefront.

Columns:

- `id`: primary key.
- `tenant_id`: foreign key to `tenants`.
- `storefront_id`: foreign key to `storefronts`.
- `status`: string enum, `running`, `completed`, `failed`.
- `total_checked`: integer default 0. Number of SKUs compared.
- `diverged_count`: integer default 0. Number of SKUs where quantities differed.
- `repairs_emitted`: integer default 0. Number of `absolute_qty` outbox rows emitted.
- `started_at`: timestamp.
- `finished_at`: nullable timestamp.
- `metadata`: nullable JSON.
- `created_at`, `updated_at`: timestamps.

Indexes:

- `(tenant_id, storefront_id, started_at)`.
- `(tenant_id, status)`.

### reconciliation_lines

Purpose: Row-level result of comparing one SKU against the channel.

Columns:

- `id`: primary key.
- `reconciliation_run_id`: foreign key to `reconciliation_runs`.
- `tenant_id`: foreign key to `tenants`.
- `storefront_id`: foreign key to `storefronts`.
- `sku_id`: foreign key to `skus`.
- `sku_code`: string (denormalized for display without joins).
- `our_qty`: integer. The quantity `compute_display_quantity` resolved to.
- `channel_qty`: nullable integer. The quantity `pullProductInventory` returned. Null if the SKU was not found on the channel.
- `diverged`: boolean.
- `repair_outbox_id`: nullable foreign key to `inventory_outbox`. Populated if a repair row was emitted.
- `created_at`: timestamp.

Indexes:

- `(reconciliation_run_id)`.
- `(tenant_id, sku_code, diverged)`.

## Relationship Diagram (text)

```text
stock_ledger_entries ──< inventory_outbox >── storefronts
                                  │
                                  └──< outbox_responses

reconciliation_runs >── storefront
reconciliation_runs ──< reconciliation_lines
reconciliation_lines ──? inventory_outbox (repair row)
reconciliation_lines ──> skus
```

## Domain Invariants

- For every `inventory_outbox` row, exactly one of `delta` or `absolute_qty` is non-null.
- An `outbox_response` row exists for every completed or failed dispatch attempt.
- A `sent` outbox row is never claimed again by the drain worker.
- A `superseded` outbox row is never dispatched.
- A `dead` outbox row is only dispatched again after a manual retry reset.
- `correlation_id` on an outbox row equals the `correlation_id` of its `ledger_entry_id`.
- `request_id` on an outbox row is unique per channel call and stable across retries (so the channel can deduplicate).
- Reconciliation tables never update ledger entries or inventory balances.

## Deferred Model Areas

- Inbound channel webhook processing.
- Serial and batch sync payload extensions (M006).
- `FOR UPDATE SKIP LOCKED` index on `inventory_outbox` (M007).
- Postgres RLS policies on outbox tables (M007).
- Multi-credential rotation per storefront.
- Outbox archival or pruning for long-lived tables.
