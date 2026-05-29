# Data Model: Channel Policies and Availability

Status: Draft

## Principles

- Every channel-policy row belongs to a tenant.
- `compute_display_quantity` is a pure projection; it writes nothing.
- Safety stocks are admin-set policy buffers, not ledger entries.
- Credential blobs are opaque; domain code must not inspect their contents.
- Location eligibility is explicit; there is no implicit fallback warehouse.
- Migrations must be SQLite-compatible for CI tests.

## Tables

### storefronts

Purpose: First-class representation of a sales channel. Each storefront has a kind, a credential blob, an eligible location pool, and a flag that says whether this service manages its stock sync.

Columns:

- `id`: primary key (bigint or ULID string).
- `tenant_id`: foreign key to `tenants`.
- `code`: string, unique per tenant.
- `name`: string.
- `kind`: string enum, one of `shopify`, `daraz`, `woocommerce`, `manual`, `pos`.
- `pool_id`: nullable foreign key to `location_pools` (optional grouping concept; nullable for M004).
- `manage_stocks`: boolean, default `true`. If `false`, this service does not push to the channel.
- `default_location_id`: non-nullable foreign key to `locations`. Must correspond to the `is_primary` row in `storefront_locations`.
- `credentials`: JSON blob, default `{}`. Opaque; never read by domain logic.
- `updated_by_actor_id`: nullable foreign key to `inventory_actors`.
- `timestamps`.

Indexes:

- unique `tenant_id`, `code`.
- `tenant_id`, `kind`.

Rules:

- `default_location_id` must reference a row in `storefront_locations` with `is_primary = true` for this storefront.
- On `default_location_id` change, update the corresponding `is_primary` rows atomically.

### storefront_locations

Purpose: Eligible source locations for a storefront. The system aggregates balances across all rows here. Exactly one row per storefront must have `is_primary = true`.

Columns:

- `storefront_id`: foreign key to `storefronts`, part of PK.
- `location_id`: foreign key to `locations`, part of PK.
- `is_primary`: boolean, default `false`.

Indexes:

- Primary key `(storefront_id, location_id)`.
- Partial unique index: `(storefront_id) WHERE is_primary = true`. On SQLite, enforce via application-layer check inside a transaction (SQLite does not support partial unique indexes in all versions; use a unique index on `(storefront_id, is_primary)` filtered through a trigger or application guard).

Rules:

- Exactly one row per storefront may have `is_primary = true`. The application must enforce this atomically.
- Detaching the primary location is forbidden. Change the primary first.
- `storefront.default_location_id` must equal the `location_id` of the `is_primary` row.

### channel_inventory_policies

Purpose: Time-windowed rules that map a storefront (+ optional SKU + optional location group) to one of seven exposure modes. Resolution: highest `priority` wins; ties broken by specificity.

Columns:

- `id`: primary key.
- `tenant_id`: foreign key to `tenants`.
- `storefront_id`: foreign key to `storefronts`.
- `sku_id`: nullable foreign key to `skus`. Null means "applies to every SKU on this storefront."
- `location_group_id`: nullable foreign key to `location_pools`. Null means "applies to every location the storefront sees."
- `mode`: JSON discriminator string with mode-specific parameters. Stored as a JSON column. Valid values and their required fields:
  - `{"mode":"physical"}`
  - `{"mode":"sellable"}`
  - `{"mode":"adjusted","buffer":N,"safety_stock":N}` (both N >= 0)
  - `{"mode":"capped","max":N}` (N >= 0)
  - `{"mode":"status_only"}`
  - `{"mode":"hidden"}`
  - `{"mode":"backorder","lead_days":N,"max_backorder":N}` (both N >= 0)
- `priority`: smallint, default 100. Higher number wins.
- `active_from`: nullable timestamp UTC. Null means "active since the beginning."
- `active_to`: nullable timestamp UTC. Null means "active indefinitely." Exclusive upper bound.
- `updated_by_actor_id`: nullable foreign key to `inventory_actors`.
- `timestamps`.

Indexes:

- `tenant_id`, `storefront_id`, `sku_id`, `priority DESC` (mirrors Rust migration `ix_policies_resolve`).
- `tenant_id`, `storefront_id`, `active_from`, `active_to`.

Rules:

- `active_to` must be strictly greater than `active_from` when both are set. A zero-length window is rejected.
- Two active policies with the same `(storefront_id, sku_id, location_group_id, priority)` produce a conflict; the system returns `inventory.policy_overlap` on write.

Specificity formula (computed in PHP, not stored):

```
specificity = (sku_id !== null ? 2 : 0) | (location_group_id !== null ? 1 : 0)
```

Result ranking: sku+group (3) > sku-only (2) > group-only (1) > neither/fallback (0).

### safety_stocks

Purpose: Admin-set quantity buffers per `(tenant, sku, location)`. Feeds the `adjusted` mode formula. Never modified by ledger writes or balance projection.

Columns:

- `tenant_id`: foreign key to `tenants`, part of PK.
- `sku_id`: foreign key to `skus`, part of PK.
- `location_id`: foreign key to `locations`, part of PK.
- `qty`: non-negative integer, default 0.
- `updated_by_actor_id`: nullable foreign key to `inventory_actors`.
- `updated_at`: timestamp.

Indexes:

- Primary key `(tenant_id, sku_id, location_id)`.
- `tenant_id`, `sku_id`.
- `tenant_id`, `location_id`.

Rules:

- `qty` must be >= 0. Negative values are rejected by application validation before the upsert.
- Application-layer upsert (insert or update) on every set call. No separate create/update endpoints.
- No `created_at` — the row is identified by its composite key; `updated_at` records the last admin change.

### location_pools (advisory — may already exist from M003)

Purpose: Named groups of locations used as `location_group_id` on policies. If M003 does not introduce this table, M004 may introduce a minimal version.

Columns:

- `id`: primary key.
- `tenant_id`: foreign key to `tenants`.
- `name`: string.
- `timestamps`.

Indexes:

- `tenant_id`.

Note: If M003 has already created a `location_pools` or `transfer_pools` table, M004 should reuse it rather than creating a parallel table. The migration must check existence before creating.

## Derived Values

### compute_display_quantity

This is not a database column. It is a PHP service function that takes:

- `$sku_id`
- `$storefront` (Storefront model)
- `$balances` (collection of InventoryBalance models already filtered to eligible locations)
- `$policies` (collection of ChannelInventoryPolicy models already filtered to this storefront)
- `$now` (Carbon UTC timestamp)

And returns a `DisplayQuantity` value object:

```php
// qty: ?int   — null means Hidden / do not sync
// mode_used: string enum value
// policy_applied: ?int (policy id) — null means tenant default Sellable
// reason: string — human-readable derivation, required, never null
```

Formulas by mode:

```
physical:    qty = sum(on_hand)
             reason = "physical sum = {sum}"

sellable:    qty = sum(available)
             reason = "sellable sum = {sum}"

adjusted:    qty = max(0, sum(available) - buffer - safety_stock)
             reason = "adjusted: max(0, available {a} - buffer {b} - safety {s}) = {qty}"

capped:      qty = min(max, sum(available))
             reason = "capped: min(available {a}, max {max}) = {qty}"

status_only: qty = (sum(available) > 0) ? 1 : 0
             reason = "status_only: available {a} -> {qty}"

hidden:      qty = null
             reason = "hidden: skip sync"

backorder:   qty = min(sum(available) + sum(incoming), max_backorder)
             reason = "backorder lead_days={d}: min(available {a} + incoming {i}, cap {cap}) = {qty}"
```

Where `sum(available)` and `sum(incoming)` are summed across the resolved eligible location set.

### Policy resolution algorithm

```
1. Filter policies where tenant_id = storefront.tenant_id AND storefront_id = storefront.id.
2. Filter where sku_id IS NULL OR sku_id = $sku_id.
3. Filter where is_active_at($now):
       (active_from IS NULL OR active_from <= $now)
       AND (active_to IS NULL OR $now < active_to)
4. Sort descending by (priority, specificity).
5. Take the first result. If none: use ChannelExposureMode::Sellable with policy_applied = null.
```

## Domain Invariants

- For each `(storefront_id)`, exactly one `storefront_locations` row has `is_primary = true`.
- `storefront.default_location_id` equals the `location_id` of the `is_primary` row for that storefront.
- `safety_stocks.qty` is always >= 0.
- `compute_display_quantity` makes no writes.
- `channel_inventory_policies.active_to > active_from` when both are set.
- Location resolution never silently falls back to an unconfigured warehouse.

## Deferred Model Areas

- Outbox table and sync dispatch (Milestone 005).
- Per-policy audit log beyond `updated_by_actor_id`.
- Credential encryption at the application layer.
- Postgres partial unique index for `is_primary` (SQLite workaround documented above).
- `location_pools` full definition if not introduced by M003.
