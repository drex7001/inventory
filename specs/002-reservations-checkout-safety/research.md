# Research Notes: Reservations + Checkout Safety

Status: Draft
Milestone: 002

## Decision: Row lock (`lockForUpdate` on balance row) instead of Postgres advisory locks for concurrency

Rationale:
The prior Rust design used `pg_advisory_xact_lock` on a hash of `(tenant, sku, location)` to serialize the reservation hot path without blocking unrelated rows. That approach is Postgres-specific and cannot run against SQLite. The M001 commitment to SQLite-portable migrations and tests must hold through M002. A `lockForUpdate` on the `inventory_balances` row for the target `(tenant_id, sku_id, location_id)` achieves the same mutual exclusion for the application's concurrency domain: only one transaction can hold the write lock on that balance row at a time, so two concurrent reservations for the same SKU/location are serialized correctly.

SQLite test posture: SQLite uses file-level write serialization. In the test environment a `lockForUpdate` call is a no-op at the database level, but the transactions are still serialized by SQLite's write lock. Test assertions about concurrent rejection are still valid because the test suite runs sequentially.

Rejected alternative: Apply `pg_advisory_xact_lock` directly via a raw DB statement. This would break SQLite tests and require driver-conditional code in the service layer, adding complexity before it is needed. Postgres advisory locks are deferred to Milestone 007 (Production Hardening), where all Postgres-specific optimizations will be introduced together.

Legacy pain it fixes: The legacy system had no row lock on stock writes. Two concurrent POS terminals could both read `sellable_qty = 1`, both deduct 1, and produce `sellable_qty = -1`. The 2026-02-11 audit CSV documented dozens of negative `sellable_qty` rows as a direct result.

## Decision: Separate `reservations` table instead of encoding state in the ledger

Rationale:
The prior Rust design and the reservation SQL migration both used a dedicated `reservations` table with a typed lifecycle state column. The alternative of encoding reservation state purely in the ledger (inferring state from unmatched Reserve/Release pairs) would require a non-trivial read query to determine current state, make the commit endpoint slower, and make the reaper query harder to index. A separate table lets the reaper scan for `state = pending AND expires_at <= now()` with a simple indexed query.

Rejected alternative: Derive reservation state by folding the ledger. This is architecturally pure (single source of truth in the ledger) but operationally expensive. The `reservations` table is consistent with the M001 pattern of maintaining a projection (`inventory_balances`) alongside the ledger for read performance.

Legacy pain it fixes: The legacy system had no reservation concept at all. Stock was deducted at the moment of sale. This meant no mechanism existed to hold stock during multi-step checkout flows; overselling was a natural consequence.

## Decision: `is_expired` predicate checks `expires_at <= now()` regardless of the state column

Rationale:
The reaper is a best-effort batch job, not a real-time trigger. Between the moment a reservation's `expires_at` passes and the next reaper tick, the reservation row still has `state = pending`. If the commit endpoint trusted the state column and ignored `expires_at`, a caller could commit an expired reservation before the reaper ran. The `is_expired` predicate (`state = pending AND expires_at IS NOT NULL AND expires_at <= now()`) is evaluated at the time of each operation, making expiry enforcement independent of reaper timeliness. This matches the prior Rust implementation exactly (`Reservation::is_expired`).

Rejected alternative: Rely on the state column alone. Requires the reaper to run with zero lag to be correct. That is not achievable and introduces a time window of vulnerability.

Legacy pain it fixes: No expiry concept existed in the legacy system. There was no mechanism to reclaim frozen stock from abandoned carts; warehouse staff manually corrected balances when discrepancies were noticed.

## Decision: Reaper relaxes M001 NFR-004 ("no worker for correctness") — with a bounded correctness guarantee

Rationale:
M001 NFR-004 required the system to be correct without a queue worker because M001 writes (receipts, adjustments, opening balances) are not time-bounded. Reservations are different: they have an `expires_at` field, and the `reserved` quantity they hold is not freed until a Release or Expire transition. If the reaper never ran, expired reservations would permanently block `available` stock. A periodic reaper is therefore required for the system to remain operationally useful over time.

The correctness guarantee is bounded: the system is always correct with respect to preventing overselling (expired reservation rejection at commit time is not reaper-dependent), but the reclamation of held stock is delayed until the next reaper tick. Operators must configure the reaper schedule to match their acceptable hold-recovery latency.

Rejected alternative: Real-time expiry via database triggers or a queue job per reservation. Triggers are not SQLite-portable. Per-reservation queue jobs require a queue worker that could back up under load and may fire late regardless. The batch reaper pattern, borrowed from the prior Rust `reaper.rs` design, is simpler to operate and monitor.

Legacy pain it fixes: No expiry worker existed in the legacy system. Stale stock holds accumulated indefinitely.

## Decision: Two distinct POS flows — quick sale and cart commit — instead of a unified endpoint

Rationale:
The prior Rust `handlers/pos.rs` design explicitly distinguished the two cases: quick sale (no reservation, direct `PosSale` deduction) and cart-to-commit (Commit + PosSale per line). Unifying them into one endpoint with optional `reservation_id` fields would work but would make the common quick-sale path carry the complexity of the cart flow. Separate endpoints make the POS firmware integration simpler: the terminal knows at checkout time whether it is operating in quick-sale mode or cart mode. The cart-commit endpoint handles mixed lines (some with reservation, some without) for cases where the cart was partially pre-reserved.

Rejected alternative: A single `POST /api/inventory/pos/sales` endpoint with an optional `reservation_id` per line. Rejected because the locking strategy differs: quick sales lock only the balance row; cart commits also lock the reservation row. Combining them complicates the service layer.

Legacy pain it fixes: The legacy system had no concept of a cart reservation transitioning to a sale. POS terminals called a single deduction function. This worked for simple cases but caused double-deductions when a backend order was also confirmed.

## Decision: `source_kind` + `source_data` JSON instead of a polymorphic FK table

Rationale:
The prior Rust `ReservationSource` enum used a tagged JSON representation (`kind` tag + variant fields). The equivalent in Laravel is a `source_kind` string column and a `source_data` JSON column. This avoids a separate `reservation_sources` table with a polymorphic foreign key, which would complicate the join path for simple reads and add migration complexity for each new source type. JSON is flexible enough to carry `cart_id`, `order_id`, `station`, and future fields without schema changes.

Rejected alternative: Polymorphic FK table (`reservation_sources` with `sourceable_type` / `sourceable_id`). Adds join complexity and a migration for each new source variant. The JSON column approach matches the prior Rust design's `source_data: JSONB` column directly.

Legacy pain it fixes: Legacy stock deductions had no originating context stored. Investigations into why stock was decremented required manual log searches.

## Decision: Six new movement types added to the existing `MovementType` enum; no new enum column migration required

Rationale:
The M001 `movement_type` column is a string backed by a PHP enum. Adding new cases to the PHP enum does not require a DDL migration. This is consistent with how M001 handled the initial set of movement types. The balance projector switch/match is extended with new cases; exhaustiveness is enforced by PHP match expressions that throw on unhandled cases in tests.

Rejected alternative: A separate `reservation_ledger_entries` table for reservation movements. This would split the audit trail and complicate the M001 replay verifier, which expects all movements in `stock_ledger_entries`.

## Decision: Balance response field name `available` supersedes `sellable` from M001

Rationale:
M001 `spec.md` and `contracts/api.md` used `sellable` as the derived quantity label. The prior Rust design used `available`. The M001 `BalanceProjector` formula uses `recompute_available`. Now that `reserved` and `committed` carry live values, the field name `available` is more accurate: it is the stock that can be allocated to a new reservation or sale. `sellable` implied a consumer-visible concept that is actually governed by channel policies (Milestone 004). Renaming to `available` in M002 avoids introducing a `sellable` concept that will be replaced again at Milestone 004.

Rejected alternative: Keep `sellable` from M001. Creates a naming inconsistency between the service API and the prior domain model, and requires another rename at Milestone 004.

Legacy pain it fixes: The legacy `sellable_qty` column was computed inconsistently across tables. A single canonical `available` field with a defined formula removes ambiguity.

## Decision: Reaper uses `lockForUpdate` per row with re-check, not `SKIP LOCKED`

Rationale:
The prior Rust `reaper.rs` noted `FOR UPDATE SKIP LOCKED` as the intended approach for Postgres. In Laravel with SQLite-portable code, `SKIP LOCKED` is not available on all drivers. The safe portable approach is to use `lockForUpdate` on the reservation row, re-read the state inside the transaction, and skip if no longer pending. This is slightly less efficient for a heavily contended row but reservation rows are only contended between the reaper and a concurrent commit, which is rare. The batch query (select expired pending rows) runs outside the per-row transaction, so the overall scan is still indexed and fast.

Rejected alternative: `SKIP LOCKED` batch. Postgres-only, not SQLite-compatible. Deferred to Milestone 007.

## Open Questions

- Should the default cart reservation expiry (e.g. 15 minutes) be configurable per source kind, or a single global config value? The current spec uses a single `inventory.reservation_ttl_seconds` config with optional per-request override.
- Should `transfer_hold` source kind reservations respect the same expiry TTL, or are they indefinite by default? Transfer holds are modeled here but the Transfers milestone (003) may impose its own lifecycle rules.
- Should the reaper report reaped counts to a log channel or an outbox for monitoring? The current spec outputs to artisan console output only; a monitoring hook could be added at Milestone 007.
- The `SaleShipment` movement type implies a warehouse fulfillment flow. Is there a need for a `POST /api/inventory/shipments` endpoint in M002, or is `SaleShipment` only written by the Transfers milestone? Current decision: `SaleShipment` movement type is specced and the projector handles it, but no `shipments` endpoint is introduced until Milestone 003.
- Should the POS scan endpoint resolve barcodes via a barcode-to-SKU mapping table, or is `barcode` treated as `sku_code` directly for M002? Current assumption: `barcode` resolves to `sku_code` via a column on the `skus` table; a `barcode` column is added to `skus` in this milestone.
