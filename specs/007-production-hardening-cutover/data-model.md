# Data Model: Production Hardening + Cutover

Status: Draft

## Principles

- All domain tables from M001–M006 gain Row-Level Security in this milestone;
  no new application columns are required for RLS, only Postgres-level policy
  objects.
- Advisory lock functions are database functions, not tables; they have no
  persistent state.
- New tables in M007 are for auth (api_keys extension, roles), cutover state
  management, and connector run logs.
- All new tables carry `tenant_id` where the row belongs to a tenant; tables
  that are cross-tenant administrative records (e.g., `cutover_phases`) still
  carry `tenant_id` as the partition key.
- Quantities remain integers. No schema-breaking changes to M001–M006 tables.

---

## Postgres-Only Objects (guarded by driver check in migrations)

### RLS enablement

Applied to every domain table from M001–M006:

```sql
-- Applied per table in the Postgres-specific migration.
ALTER TABLE <table> ENABLE ROW LEVEL SECURITY;

CREATE POLICY tenant_iso ON <table>
    USING (tenant_id = current_setting('app.tenant_id', true)::uuid);
```

Tables receiving RLS in M007:

- `tenants` (policy: `id = current_setting('app.tenant_id', true)::uuid`)
- `inventory_actors`
- `skus`
- `locations`
- `stock_ledger_entries`
- `inventory_balances`
- `legacy_stock_snapshots`
- `legacy_stock_snapshot_lines`
- `inventory_drift_reports`
- `inventory_drift_lines`
- `reservations` (added M002)
- `transfers` (added M003)
- `transfer_items` (added M003; policy traverses via `transfers.tenant_id`)
- `storefronts` (added M004)
- `channel_inventory_policies` (added M004)
- `storefront_locations` (added M004; policy traverses via `storefronts.tenant_id`)
- `inventory_outbox` (added M005)
- `inventory_units` (added M006)
- `api_keys` (added M007)
- `cutover_phases` (added M007)
- `cutover_events` (added M007)
- `user_inventory_roles` (added M007)

Note on `tenants` table: the RLS policy for `tenants` uses the `id` column as
the comparand rather than `tenant_id` (which is a self-referential concept). A
request may only read its own tenant row.

### Advisory lock functions

```sql
CREATE OR REPLACE FUNCTION inv_lock_key(
    p_tenant   UUID,
    p_sku      UUID,
    p_location UUID
) RETURNS BIGINT
LANGUAGE sql IMMUTABLE AS $$
    SELECT hashtextextended(
        p_tenant::text || ':' || p_sku::text || ':' || p_location::text,
        0
    )
$$;

CREATE OR REPLACE FUNCTION inv_lock_balance(
    p_tenant   UUID,
    p_sku      UUID,
    p_location UUID
) RETURNS VOID
LANGUAGE sql AS $$
    SELECT pg_advisory_xact_lock(inv_lock_key(p_tenant, p_sku, p_location))
$$;
```

These functions are Postgres-only. The Laravel service calls
`DB::statement('SELECT inv_lock_balance(?, ?, ?)', [$tenantId, $skuId, $locationId])`
at the start of each reservation/commit/sale write transaction. On SQLite (test
environment), this call is skipped via a driver guard in the LedgerWriter
service.

---

## New Tables (SQLite-portable)

### api_keys

Purpose: Per-tenant API keys replacing the shared M001 key. Secrets are hashed;
the raw secret is returned only at creation time.

Columns:

- `id`: primary key UUID.
- `tenant_id`: foreign key to `tenants`.
- `name`: string, human-readable label.
- `prefix`: string, first 8 characters of the raw key for display (`inv_XXXXXX`).
- `hashed_secret`: string, bcrypt hash of the full raw key.
- `scopes`: JSON array of scope strings (e.g., `["inventory.read", "inventory.write"]`).
- `created_by_user_id`: nullable foreign key to `users`.
- `last_used_at`: nullable timestamp.
- `expires_at`: nullable timestamp.
- `revoked_at`: nullable timestamp; non-null means revoked.
- `created_at`, `updated_at`: timestamps.

Indexes:

- unique `prefix` (for fast lookup during auth; the prefix is sent by the client
  as the first 8 chars of the key to allow hash lookup without scanning all keys).
- `tenant_id`, `revoked_at` where `revoked_at IS NULL` (active keys per tenant).

Rules:

- A key is active if `revoked_at IS NULL` and (`expires_at IS NULL` OR
  `expires_at > now()`).
- On authentication, the service looks up the row by `prefix`, then verifies the
  full key against `hashed_secret`.
- `scopes` is validated against a known scope list at creation time.

Known scopes:

| Scope                    | Permits                                          |
|--------------------------|--------------------------------------------------|
| `inventory.read`         | GET balance, ledger, drift report endpoints      |
| `inventory.write`        | POST movement, opening balance, receipt, adjust  |
| `inventory.admin`        | API key management, role management              |
| `inventory.cutover`      | Cutover advance and rollback endpoints           |
| `inventory.parity`       | Parity verification and connector endpoints      |

### inventory_roles

Purpose: Named roles with scope arrays for user authorization.

Columns:

- `id`: primary key.
- `name`: string, unique within the application (not per-tenant; roles are
  global definitions).
- `scopes`: JSON array of scope strings.
- `description`: nullable string.
- `created_at`, `updated_at`: timestamps.

Indexes:

- unique `name`.

Seeded roles:

| Name                    | Scopes                                                          |
|-------------------------|-----------------------------------------------------------------|
| `inventory_viewer`      | `inventory.read`                                                |
| `inventory_operator`    | `inventory.read`, `inventory.write`                             |
| `inventory_manager`     | `inventory.read`, `inventory.write`, `inventory.parity`         |
| `inventory_admin`       | all scopes                                                      |
| `inventory_cutover_lead`| `inventory.read`, `inventory.cutover`, `inventory.parity`       |

### user_inventory_roles

Purpose: Assignment of inventory roles to users within a tenant.

Columns:

- `id`: primary key.
- `tenant_id`: foreign key to `tenants`.
- `user_id`: foreign key to `users`.
- `inventory_role_id`: foreign key to `inventory_roles`.
- `granted_by_user_id`: nullable foreign key to `users`.
- `granted_at`: timestamp.
- `revoked_at`: nullable timestamp.
- `created_at`, `updated_at`: timestamps.

Indexes:

- unique `tenant_id`, `user_id`, `inventory_role_id` where `revoked_at IS NULL`
  (one active grant per role per user per tenant).
- `tenant_id`, `user_id` (resolve effective scopes for a user).

### cutover_phases

Purpose: Current cutover phase per tenant, with optional per-SKU overrides.

Columns:

- `id`: primary key.
- `tenant_id`: foreign key to `tenants`, unique (one row per tenant).
- `phase`: string enum, `shadow`, `dual_write`, `primary`.
- `gate_passed_at`: nullable timestamp; set when the shadow gate is passed.
- `dual_write_started_at`: nullable timestamp.
- `primary_started_at`: nullable timestamp.
- `notes`: nullable text.
- `created_at`, `updated_at`: timestamps.

Indexes:

- unique `tenant_id`.
- `phase`.

### cutover_sku_overrides

Purpose: Per-SKU cutover phase overrides within a tenant.

Columns:

- `id`: primary key.
- `tenant_id`: foreign key to `tenants`.
- `sku_id`: foreign key to `skus`.
- `phase`: string enum, `shadow`, `dual_write`, `primary`.
- `created_by_user_id`: nullable foreign key to `users`.
- `created_at`, `updated_at`: timestamps.

Indexes:

- unique `tenant_id`, `sku_id`.

### cutover_events

Purpose: Immutable log of all cutover state changes, gate checks, and rollbacks.

Columns:

- `id`: primary key.
- `tenant_id`: foreign key to `tenants`.
- `sku_id`: nullable foreign key to `skus` (set for SKU-level events).
- `event_type`: string enum:
  `gate_checked`, `gate_passed`, `gate_reset`, `advanced_to_dual_write`,
  `advanced_to_primary`, `rolled_back`, `legacy_writes_stopped`.
- `from_phase`: nullable string.
- `to_phase`: nullable string.
- `triggered_by_user_id`: nullable foreign key to `users`.
- `triggered_by_key_id`: nullable foreign key to `api_keys`.
- `drift_count_at_event`: nullable integer (populated for gate check events).
- `notes`: nullable text.
- `occurred_at`: timestamp.
- `created_at`: timestamp.

Indexes:

- `tenant_id`, `occurred_at`.
- `event_type`, `occurred_at`.

Rules:

- `cutover_events` is append-only. No UPDATE or DELETE by application code.

### legacy_connector_runs

Purpose: Log of live legacy connector runs for observability and gap detection.

Columns:

- `id`: primary key.
- `tenant_id`: foreign key to `tenants`.
- `started_at`: timestamp.
- `finished_at`: nullable timestamp.
- `status`: string enum, `running`, `completed`, `failed`, `connector_unavailable`.
- `rows_read`: integer default 0.
- `drift_count`: integer default 0.
- `error_message`: nullable text.
- `drift_report_id`: nullable foreign key to `inventory_drift_reports`.
- `created_at`, `updated_at`: timestamps.

Indexes:

- `tenant_id`, `started_at`.
- `status`, `started_at`.

---

## Modified Behavior on Existing Tables

### inventory_balances (M001)

No column changes. The `version` column introduced in the Rust design (used for
optimistic concurrency) is added as a migration if not already present; advisory
locks replace the need for optimistic retry on the hot path.

### stock_ledger_entries (M001)

No column changes. The `tenant_id` column is already present and indexed. The
advisory lock is acquired before the SELECT/INSERT sequence in LedgerWriter.

### reservations (M002)

No column changes. The advisory lock replaces the M002 `FOR UPDATE` on
`inventory_balances`; the reservation table itself does not need a lock beyond
the unique constraint on `(tenant_id, idempotency_key)`.

### inventory_outbox (M005)

No column changes. The drain query is updated to use `FOR UPDATE SKIP LOCKED`.
This is a query change, not a schema change.

---

## Domain Invariants (M007 additions)

- `SET LOCAL app.tenant_id` must be set before any domain query within a
  request transaction; the RLS policy on every table enforces this.
- The advisory lock for (tenant, SKU, location) must be held before reading
  and updating `inventory_balances` on any reservation, commit, or sale write.
- `cutover_events` rows are never updated or deleted.
- `api_keys.hashed_secret` is never returned via API response.
- A tenant in `primary` phase sends no writes to the legacy MySQL path.

---

## Indexes Added in M007 (review of M001–M006 tables)

Hot-path queries identified for index review:

| Table                    | New or Modified Index                                    | Reason                                      |
|--------------------------|----------------------------------------------------------|---------------------------------------------|
| `stock_ledger_entries`   | `(tenant_id, sku_id, location_id, occurred_at DESC)`     | Balance replay and ledger read ordering     |
| `inventory_balances`     | Already has `(tenant_id, sku_id)`. Add `(tenant_id, location_id)` | Location-based balance scans       |
| `reservations`           | `(tenant_id, sku_id, location_id, state)` partial `WHERE state='pending'` | Reaper and balance check queries |
| `inventory_outbox`       | `(storefront_id, available_after) WHERE status='pending'` | Already in M005; confirm retained          |
| `legacy_connector_runs`  | `(tenant_id, started_at DESC)`                           | Recent run lookup for gap detection         |
| `cutover_events`         | `(tenant_id, occurred_at DESC)`                          | Gate check audit queries                    |

---

## Deferred Model Areas

- Legacy `stock_availability` table decommission DDL (DROP columns, rename table,
  archive partitioning). Post-cutover operations only.
- GraphQL schema changes.
- Multi-region read replica routing.
