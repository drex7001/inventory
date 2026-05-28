# Warehouses — TES Inventory Engine

> **What this document is.** The canonical warehouse model. Covers naming, the full data shape, the pool model, storefront↔warehouse mapping rules, fulfilable-cities routing, the transfer state machine, the current-warehouse user context for ops, and why supplier facilities are deliberately *not* warehouses in this system.
>
> Read [`spec.md`](spec.md) for FR-015..FR-020 (the warehouse-related functional requirements), [`constitution.md`](constitution.md) Articles XI–XIII (the non-generalization rules), [`architecture.md` §3.2](architecture.md) for the in-line architecture callout, and [`integrations.md` §3.1](integrations.md) for the ops admin endpoints that manage warehouses.

## 1. Vocabulary: `Location` vs "warehouse"

The team's everyday word is **warehouse**. The Rust type is **[`Location`](../crates/inventory-core/src/location.rs)** with `kind = Warehouse`.

`Location` is generalized because the same data model and ledger pipeline serve four kinds of stock-holding place:

| `LocationKind` | What it is |
|---|---|
| `Warehouse` | A physical warehouse we own. The team's default mental model. |
| `Store` | A retail / POS-bearing location. Holds stock for over-the-counter sale. |
| `Virtual` | A logical bucket not tied to physical space (e.g. "online reserved", "promotional hold"). |
| `Transit` | In-flight stock between two of our own locations. |

Forking the type into `Warehouse` / `Store` / `Virtual` / `Transit` would just duplicate the ledger machinery. The kind enum is the discriminator. In docs and admin UIs we say "warehouse" because that's the user's word; in code we say `Location` because that's the type.

### What `LocationKind` deliberately doesn't have

`Supplier` is **not** a `LocationKind`. The legacy [`supplierfacility`](../../tops/database/default.sql) table conflated owned warehouses (marked with the magic id `suppliers_id = 274`) with supplier facilities, and that conflation was checked in 30+ places. We refuse to reproduce it (constitution Article XI).

Supplier identity for `SupplierReturnShipment` and PO receipts lives on the ledger row's `source_doc_type = PurchaseOrder | Return` plus `source_doc_id`. If we later need supplier master data (addresses, contact, payment terms), it lives in a separate `suppliers` table — never as a location.

## 2. The data shape

```rust
pub struct Location {
    pub id: LocationId,
    pub tenant_id: TenantId,
    pub code: String,           // human-readable: "WH-CMB", "ST-K"
    pub name: String,           // "Colombo Main Warehouse"
    pub kind: LocationKind,
    pub pool_id: Option<PoolId>,
    pub sellable: bool,

    // Address & contact: optional because Virtual / Transit don't have them.
    pub street_address: Option<String>,
    pub city: Option<String>,
    pub province: Option<String>,
    pub postal_code: Option<String>,
    pub region: Option<String>,
    pub telephone_1: Option<String>,
    pub telephone_2: Option<String>,

    pub fulfilable_cities: Vec<String>,   // empty = no restriction
}
```

| Field | Required for | Notes |
|---|---|---|
| `code` | All kinds | Unique per tenant. The PHP adapter and POS terminal address locations by code. |
| `name` | All kinds | Display only. |
| `pool_id` | Optional | See §3 below. |
| `sellable` | All kinds | If `false`, storefronts won't be offered stock from this location. Mirrors legacy `supplierfacility.sellable`. |
| Address fields | Warehouse, Store | Optional but expected. Reporting and shipment manifests read them. |
| `fulfilable_cities` | Warehouse, Store | Empty list = location can fulfil to any city. Non-empty = order routing must match one of these. |

The Postgres shape is in [`20260601001000_skus_locations_units.up.sql`](../crates/inventory-db/migrations/20260601001000_skus_locations_units.up.sql). `fulfilable_cities` is `TEXT[]` with a GIN index for fast city lookups.

## 3. Pools and the storefront ↔ location relationship

A **`Pool`** is a named group of locations and storefronts. The Rust type:

```rust
pub struct Pool {
    pub id: PoolId,
    pub tenant_id: TenantId,
    pub code: String,
    pub name: String,
}
```

The legacy `pool_id` column shared across `storefronts` and `supplierfacility` is what we replicate here, but explicitly named and managed.

### Resolution order: which location sources a sale or display?

When a storefront serves a request — display a quantity, accept an order — the engine resolves the location as follows:

1. **Request names a location.** If the request body or the `X-Current-Location` header specifies one, use it. Validated against `storefront_locations` (the storefront must be linked to it).
2. **Storefront's `default_location_id`.** Use the storefront's configured primary fulfilment location.
3. **Otherwise → error.** No silent fallback. This is constitution Article XI.

`storefront_locations` is the M2M of every location a storefront is allowed to source from. The `is_primary` flag on each row mirrors `default_location_id` (only one primary per storefront, enforced by a partial unique index).

### Pool semantics

A storefront in pool P **may** source from any Warehouse-kind location in pool P, but the explicit `storefront_locations` rows are the gate. Pools exist to make admin actions easier — "every storefront in this pool now uses Kandy as primary" — but the engine never silently widens the eligible set beyond `storefront_locations`.

The legacy "set warehouse as default cascades to all storefronts in pool" ripple is **not** automatic in the Rust system. It's an explicit admin action: `POST /v1/admin/pools/:id/set-primary-location` which updates each storefront in one transaction with audit rows. The cascade is visible; nothing is implicit.

## 4. Fulfilable cities and order routing

Each Warehouse / Store carries `fulfilable_cities: Vec<String>`. The semantics:

- **Empty list** → no restriction. The location can fulfil orders for any city.
- **Non-empty** → an order's shipping city must match one of these (case-insensitive). Mirrors the legacy [`Shipment_controller::city_exists()`](../../tops/application/controllers/Shipment_controller.php) check.

The pure check function lives on `Location`:

```rust
impl Location {
    pub fn can_fulfil_city(&self, city: &str) -> bool { ... }
}
```

Order routing is **not** in scope for the inventory engine — that lives in the orders / shipment service. The engine's job is to expose `fulfilable_cities` accurately and to filter availability queries by it when the caller asks. A future `GET /v1/availability?sku=X&shipping_city=Colombo` query will use the GIN index to find eligible locations in a single round trip.

## 5. Transfer state machine

Inter-warehouse transfers have a typed state machine in [`inventory-core::transfer`](../crates/inventory-core/src/transfer.rs). The legacy system encoded these as raw integers (10 / 50 / 80 / 120) compared throughout the codebase. Constitution Article XIII says: no raw integers.

```text
                              cancel()
   Pending ─── add ──▶ Processing ─── ship ──▶ InTransit ─── receive ──▶ Completed
      │                    │                        │
      └─── cancel ─────────┴───────── cancel ───────┘
```

| State | Ledger effect | Stock at origin | Stock at destination |
|---|---|---|---|
| `Pending` | — | unchanged | unchanged |
| `Processing` | — (items added but not shipped) | unchanged | unchanged |
| `InTransit` | `TransferShipment` written at origin | `on_hand --`, `in_transfer ++` | unchanged |
| `Completed` | `TransferReceipt` written at destination | unchanged from InTransit | `on_hand ++`, `in_transfer --` |
| `Cancelled` | If shipped: reversing `TransferReceipt` at origin (same `correlation_id`) | rolled back | rolled back |

### Transitions are compiler-enforced

`TransferState::transition(next)` returns `Result<TransferState, TransferStateError>`. Illegal transitions are rejected at the domain layer; the API handler maps the error to `409 Conflict`. Property-tested in [`crates/inventory-core/src/transfer.rs`](../crates/inventory-core/src/transfer.rs).

### Discrepancies at receipt

When the destination receives fewer units than were shipped, the operator records the discrepancy in the receive payload. The engine writes the `TransferReceipt` for what actually arrived, plus an `AdjustOut` ledger entry at the destination with reason `TRANSFER_DISCREPANCY` for the missing units. The transfer still moves to `Completed`; the discrepancy is a separate auditable event.

### Schema

[`20260601009000_transfers.up.sql`](../crates/inventory-db/migrations/20260601009000_transfers.up.sql) — `transfers` table with `state transfer_state NOT NULL`, plus a `transfer_items` child table. CHECK constraints prevent terminal-state corruption (`Completed` rows must have a `receipt_entry_id`, `InTransit` rows must have a `shipment_entry_id`).

## 6. Current-warehouse user context for ops

The legacy app stored a `currentwarehouse` value per user in a config table and silently defaulted to `2` when missing. Both problems — server-side state and silent default — are anti-patterns.

The Rust model:

- **Ops users** carry their currently selected warehouse **per request** via the `X-Current-Location` header (location code or UUID). The PHP adapter is responsible for mapping the legacy `currentwarehouse` user-config value to this header.
- **POS terminals** carry `default_storefront_id` and `station_id` in the JWT — see [`integrations.md` §3.2](integrations.md#32-pos-terminals). That's a separate, terminal-bound mechanism because POS sessions are device-pinned in a way ops sessions aren't.
- **Absence of the header on a write that needs it returns 400.** The engine does not pick a warehouse for you. This is constitution Article XI.

Switching warehouse mid-session is just sending a different header value — no token re-issue, no server-side mutation. The UI picker is a client concern.

## 7. Warehouse-level operations

Every operation that needs a location:

| Operation | How location is supplied |
|---|---|
| POS scan / sale | JWT claim `default_storefront_id` → storefront's `default_location_id` |
| Ops GRN / receipt | `X-Current-Location` header or explicit body field |
| Ops adjustment | Body field |
| Transfer create | Body fields `from_location_code`, `to_location_code` |
| Online order commit | Body field — set by the PHP order ingest after routing |
| Availability read | Query string `location` (optional) — when omitted, the storefront's default applies |

There is no "pick the first sellable warehouse" fallback. If routing isn't unambiguous the caller must specify, or the request errors.

## 8. Warehouse-aware availability

A storefront can be configured to display stock from multiple locations summed together (e.g. "Colombo + Kandy"), or from a single location, or with per-location buffers. This is the `ChannelInventoryPolicy.location_group_id` field — points at a `Pool` and the exposure mode is computed over the sum of balances at all locations in that pool.

The pure function `compute_display_quantity` in [`crates/inventory-core/src/policy.rs`](../crates/inventory-core/src/policy.rs) takes a slice of balances; the caller (sync worker) is responsible for fetching balances at the eligible locations. The engine never widens the location set beyond what the policy authorises.

## 9. What this model deliberately doesn't do

- **No warehouse-level safety stock at the storefront layer.** Safety stock is per (SKU, location) and is consulted by every storefront. If two storefronts need different safety stocks against the same warehouse, that's a `ChannelInventoryPolicy::Adjusted { safety_stock }` value, not a warehouse-level setting.
- **No automatic pool-wide cascades.** Setting a primary location for a storefront affects that storefront only. To change the primary for every storefront in a pool, call the explicit pool-level endpoint.
- **No "main warehouse" singleton.** Every reference is by id.
- **No supplier facility as a location.** See §1.

## 10. Mapping from the legacy model

| Legacy concept | New concept | Notes |
|---|---|---|
| `supplierfacility` (suppliers_id = 274) | `Location { kind: Warehouse }` | The `suppliers_id` discriminator is gone. |
| `supplierfacility` (suppliers_id ≠ 274) | (nothing in inventory engine) | Supplier master data lives separately if needed. |
| `supplierfacility.fulfilable_cities` | `Location.fulfilable_cities` | Now a proper `TEXT[]`, not a bracketed string. |
| `storefronts.default_warehouse` | `Storefront.default_location_id` + `storefront_locations.is_primary` | The flag is denormalized for admin UI; kept in sync by the repo. |
| `storefront_warehouse` | `storefront_locations` | Same M2M, more explicit name. |
| `pool_id` on `storefronts` and `supplierfacility` | `Pool` + `pool_id` on `Storefront` and `Location` | Now a first-class entity with its own CRUD. |
| `stock_transfers.status` (10/50/80/120) | `TransferState` enum | Compiler-enforced transitions. |
| `Users::get_current_user_config_val('currentwarehouse')` | `X-Current-Location` request header | Per-request, never server-side state. |

## 11. Where to read next

- [`spec.md`](spec.md) — FR-015..FR-020 for the warehouse-related requirements.
- [`constitution.md`](constitution.md) — Articles XI–XIII for the non-generalization rules this model embodies.
- [`architecture.md`](architecture.md) §3.2 — the in-line architecture callout.
- [`integrations.md`](integrations.md) §3.1 — the ops admin endpoints (`POST /v1/admin/locations`, `POST /v1/admin/pools`, `POST /v1/transfers`, …).
