# Data Model: Reservations + Checkout Safety

Status: Draft
Milestone: 002
Depends on: Milestone 001 data model

## Principles

- Every reservation row belongs to a tenant.
- Reservations are not ledger entries; they are workflow state that drives ledger entries.
- Ledger entries remain the source of truth for balance values; the reservation table is a read model for lifecycle state.
- The `reservations` table does not replace or duplicate `stock_ledger_entries`.
- `available` is always derived; it is never stored.
- Quantities are integers (no fractional stock in M2).
- Migrations must run against SQLite for test execution; Postgres-only index features are guarded.

## New Tables

### reservations

Purpose: Track soft holds on stock from the time of reservation creation to final settlement (committed, released, or expired).

Columns:

- `id`: primary key (bigint autoincrement; consistent with M001 model conventions).
- `tenant_id`: foreign key to `tenants`.
- `sku_id`: foreign key to `skus`.
- `location_id`: foreign key to `locations`.
- `actor_id`: foreign key to `inventory_actors` (who created the reservation).
- `quantity`: positive integer. Must be > 0.
- `state`: string enum, `pending`, `committed`, `released`, `expired`. Default `pending`.
- `source_kind`: string. One of `cart`, `pos`, `order_hold`, `transfer_hold`.
- `source_data`: JSON. Variant-specific context: `cart_id`, `order_id`, station, etc.
- `expires_at`: nullable timestamp (UTC). Null means the hold does not expire automatically.
- `idempotency_key`: string, max 200 chars.
- `payload_hash`: string. SHA-256 of the canonical reservation creation payload.
- `correlation_id`: nullable string. Carry-through for distributed tracing.
- `committed_at`: nullable timestamp (UTC). Set when state transitions to `committed`.
- `released_at`: nullable timestamp (UTC). Set when state transitions to `released` or `expired`.
- `metadata`: nullable JSON.
- `created_at`: timestamp.
- `updated_at`: timestamp.

Indexes:

- unique `tenant_id`, `idempotency_key`.
- `tenant_id`, `sku_id`, `location_id`, `state`.
- `tenant_id`, `source_kind`.
- `expires_at` WHERE `state = 'pending'` (Postgres only; guarded in migration).

SQLite partial index note: The reaper scan index (`WHERE state = 'pending'`) is written as a conditional raw statement in the migration, executed only when the database driver is not SQLite. The full `expires_at` index without the partial clause is always created and is sufficient for test correctness.

Rules:

- `quantity` must be > 0 at insertion; enforced at application layer and by a DB check constraint where supported.
- Once `state` is `committed`, `released`, or `expired`, it must not be changed again (terminal states). Enforced by `ReservationService`.
- `idempotency_key` is unique within a tenant. A retry with the same key and matching `payload_hash` returns the original row. A retry with the same key and different `payload_hash` returns 409.

## Modified Tables

### inventory_balances (M001 — no DDL change)

The `reserved` and `committed` columns already exist from M001 with default 0. No migration change is needed. The `BalanceProjector` is extended in PHP to write non-zero values to these columns when processing the new movement types.

### stock_ledger_entries (M001 — no DDL change)

The `movement_type` column is a string. New movement type values are valid PHP enum cases added to `app/Enums/Inventory/MovementType.php`. No DDL migration is needed.

## Derived Values

### available (computed in PHP, not stored)

```text
available = on_hand - committed - reserved - safety_stock - damaged - quality_control
```

Computed by `BalanceProjector::recomputeAvailable()` at the end of every projection step. Returned in balance API responses. Never written as a standalone column.

### is_expired (computed in PHP)

```text
is_expired = (state == 'pending') AND (expires_at IS NOT NULL) AND (expires_at <= now())
```

Evaluated by `Reservation::isExpired(Carbon $now)`. Used by `ReservationService::commit` and the reaper before any state transition.

## Movement Type Projection Rules

The following rules extend M001's `BalanceProjector`. All rules end with `recomputeAvailable()` and a `firstNegative()` check. If any field would go negative the transaction is rolled back.

| Movement type       | on_hand | reserved | committed | available side-effect                    |
|---------------------|---------|----------|-----------|------------------------------------------|
| Reserve             | —       | + qty    | —         | decreases by qty                         |
| ReleaseReservation  | —       | - qty    | —         | increases by qty                         |
| Commit              | —       | - qty    | + qty     | unchanged (reserved↓ and committed↑ net zero on available formula) |
| ReleaseCommitment   | —       | —        | - qty     | increases by qty                         |
| PosSale (no commit) | - qty   | —        | —         | decreases by qty                         |
| PosSale (committed) | - qty   | —        | - qty     | unchanged (on_hand↓ and committed↓ cancel out in available formula) |
| SaleShipment        | - qty   | —        | - qty     | unchanged (same as PosSale committed)    |

Note on PosSale with committed stock: when `reservation_id` is present on a cart-commit line, the service writes a `Commit` entry first and then a `PosSale` entry in the same transaction. The Commit entry moves qty from `reserved` to `committed`; the PosSale entry then reduces `on_hand` and `committed` together. The net effect across both entries on `available` is: `available` was reduced at Reserve time and is not further changed at settlement time.

## Domain Invariants

- For each `(tenant_id, sku_id, location_id)`, `inventory_balances.reserved` equals the sum of `quantity` for all `reservations` in `pending` state for that tuple (after the reaper runs; may lag slightly otherwise, but is corrected on each reaper tick).
- For each `(tenant_id, sku_id, location_id)`, `inventory_balances.committed` equals the net of `Commit` minus `ReleaseCommitment` and `SaleShipment` ledger entries for that tuple.
- `available` is always non-negative after any accepted write.
- A reservation's `quantity` never changes after creation.
- A reservation in a terminal state (`committed`, `released`, `expired`) is immutable.

## Deferred Model Areas

- Transfer reservations (`transfer_hold` source kind is modeled but the `transfers` table is introduced in Milestone 003).
- Postgres advisory lock helper functions (Milestone 007).
- Storefront outbox rows for reservation-driven `available` changes (Milestone 004).
- Batch and serialized-unit reservation rows.
- Postgres row-level security policies on `reservations`.
