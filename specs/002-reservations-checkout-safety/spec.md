# Feature Specification: Reservations + Checkout Safety

Feature: Reservations + Checkout Safety
Status: Draft
Created: 2026-05-29
Milestone: 002
Depends on: Milestone 001 (Core Truth + Shadow Parity)

## Why this milestone

The M001 ledger and balance projection established an authoritative stock record. Without reservations, that record is read-only at checkout time: a balance read followed by a deduction is a time-of-check / time-of-use race. On a busy POS floor or during a flash sale, two concurrent writes can both read the same available quantity, both succeed, and together ship more stock than exists. The legacy system documented this failure in the 2026-02-11 stock audit CSV, where `sellable_qty` was negative for dozens of active SKUs.

This milestone closes that gap. Every checkout path — POS terminal, online cart, order hold — must soft-hold stock before confirming a sale. The hold has an expiry so abandoned carts do not freeze inventory indefinitely. Over-reservation is made impossible at the balance write layer, not in application logic.

## Overview

Extend the inventory service with a reservation entity, its full lifecycle (Pending → Committed | Released | Expired), the ledger movements that drive balance changes, a reaper for stale holds, and POS-facing checkout endpoints. All new behavior sits on top of M001 without changing M001 ledger entries, migration files, or services.

The feature is API-first. No Blade UI is required for this milestone.

## Users

- POS cashier: scans a barcode to confirm stock, then records a quick sale or completes a cart checkout.
- Online cart service: reserves stock on add-to-cart, commits or releases on checkout.
- Order management system: places order holds and releases them when an order is cancelled.
- Warehouse operator: views open reservations for a SKU/location.
- Engineer/operator: monitors reaper runs and checks expired reservation counts.

## User Stories

### US1: Reserve Stock for a Cart

As an online cart service, I need to place a soft hold on stock when a customer adds a product to their cart, so that the same units cannot be sold to another customer before the first customer completes or abandons checkout.

Acceptance criteria:

- Given a valid tenant, SKU, location, quantity, source kind `cart`, and idempotency key, the system creates a reservation in `pending` state and writes a `Reserve` ledger entry.
- Given the same idempotency key submitted again with the same payload, the system returns the original reservation without creating a duplicate.
- Given the same idempotency key with a different payload, the system returns 409.
- Given a quantity that would make `available` negative, the system rejects the reservation with `inventory.insufficient_available`.
- Given a new reservation, `inventory_balances.reserved` increases by the reservation quantity and `available` decreases by the same amount.

### US2: Commit a Reservation

As an online cart service or order management system, I need to promote a pending reservation to committed when the customer confirms payment, so that the stock is moved from `reserved` to `committed` and cannot be re-reserved.

Acceptance criteria:

- Given a reservation in `pending` state that has not expired, the commit endpoint transitions it to `committed`, writes a `Commit` ledger entry, decreases `reserved`, increases `committed`, and leaves `on_hand` unchanged.
- Given a reservation that is `expired` or already `committed` or `released`, the commit endpoint returns `inventory.reservation_not_pending`.
- Given a pending reservation where `expires_at` has passed at the moment of commit, the system treats it as expired and returns `inventory.reservation_expired`.

### US3: Release a Reservation or Commitment

As an online cart service, I need to release a reservation when a customer abandons their cart, so that the held stock becomes available to other buyers.

Acceptance criteria:

- Given a reservation in `pending` state, the release endpoint transitions it to `released`, writes a `ReleaseReservation` ledger entry, and decreases `reserved` so `available` increases.
- Given a reservation in `committed` state, the release endpoint transitions it to `released`, writes a `ReleaseCommitment` ledger entry, and decreases `committed`.
- Given a reservation already in `released` or `expired` state, the release endpoint returns `inventory.reservation_already_terminal`.

### US4: Expire Stale Reservations Automatically

As an engineer/operator, I need expired pending reservations to be released without manual intervention, so that abandoned carts do not permanently freeze stock.

Acceptance criteria:

- Running `php artisan inventory:reap-reservations` finds all pending reservations where `expires_at` is in the past.
- For each such reservation, the command writes a `ReleaseReservation` ledger entry and transitions the reservation to `expired`.
- The command is idempotent: reservations already expired or released are skipped.
- The command reports how many reservations were reaped.
- If an expired reservation is presented to the commit endpoint before the reaper runs, it is still rejected with `inventory.reservation_expired` because the `is_expired` predicate checks `expires_at` against now, not against the state field.

### US5: POS Quick Sale

As a POS cashier, I need to record an immediate sale without a prior reservation, so that walk-up customers with no cart can be served quickly.

Acceptance criteria:

- Given a valid SKU, location, quantity, cashier actor, and idempotency key, the system deducts `on_hand` by writing a `PosSale` ledger entry inside a database transaction with a `lockForUpdate` on the balance row.
- Given a quantity that would make `on_hand` or `available` negative, the system rejects the write.
- Given an idempotency key already used for the same sale, the system returns the original ledger entry.

### US6: POS Cart Commit

As a POS cashier, I need to complete a checkout that was started on a shared cart terminal, so that stock that was reserved for the cart is correctly settled as a sale.

Acceptance criteria:

- Given a pending, non-expired reservation and a cart commit request, the system writes `Commit` + `PosSale` in a single transaction, transitions the reservation to `committed`, and decreases `on_hand` and `committed` simultaneously.
- Given a line with no prior reservation, the cart commit request treats that line as a quick sale.
- The entire multi-line cart succeeds or fails atomically under one idempotency key.

### US7: Scan a Barcode

As a POS cashier, I need to scan a barcode to check current availability for a SKU at a location, so that I can confirm stock before attempting a sale.

Acceptance criteria:

- Given a valid barcode (resolved to a SKU code) and optional location override, the scan endpoint returns `on_hand`, `available`, and `reserved` for the resolved SKU and location.
- Given an unrecognised barcode, the endpoint returns 404.
- The scan endpoint does not write any ledger entries.

### US8: Read Open Reservations

As a warehouse operator, I need to list open reservations for a SKU or location, so I can investigate stock discrepancies.

Acceptance criteria:

- The reservation list endpoint supports filtering by SKU code, location code, state, and source kind.
- Results are paginated.
- Expired pending reservations appear with state `pending` until the reaper processes them; the response includes `expires_at` so consumers can calculate expiry themselves.

## Functional Requirements

- FR-001: The system MUST support a `reservations` table with tenant partitioning and the lifecycle states `pending`, `committed`, `released`, and `expired`.
  Why: Without a first-class reservation entity, concurrent carts cannot hold stock independently; the legacy system had no such table and suffered overselling.

- FR-002: The system MUST record a `source_kind` (`cart`, `pos`, `order_hold`, `transfer_hold`) and a `source_data` JSON column on every reservation.
  Why: Without source attribution, operations teams cannot identify which system created a hold or correlate a frozen balance with its origin.

- FR-003: Reservation creation MUST check `available` quantity inside a database transaction with a `lockForUpdate` on the balance row before writing the `Reserve` ledger entry.
  Why: Without a row lock the check and the write are a race; two concurrent cart adds for the last unit both see available > 0 and both succeed.

- FR-004: The system MUST reject a reservation that would make `available` negative with the error code `inventory.insufficient_available`.
  Why: The 2026-02-11 audit CSV shows the legacy system allowed negative `sellable_qty`; this requirement closes that failure mode at the write path.

- FR-005: `available` MUST be computed as `on_hand - committed - reserved - safety_stock - damaged - quality_control` after every projection step.
  Why: This is the canonical formula from the prior Rust design (`recompute_available`). Deviating from it would break parity between the new service and the eventual Shopify sync that reads `available`.

- FR-006: The `Reserve` movement MUST increase `reserved` and decrease `available`; `on_hand` MUST remain unchanged.
  Why: A reservation is a soft hold, not a physical departure. Changing `on_hand` at reserve time would break the replay invariant that `on_hand` equals the sum of physical movement deltas.

- FR-007: The `ReleaseReservation` movement MUST decrease `reserved` and increase `available`; `on_hand` MUST remain unchanged.
  Why: Symmetric with FR-006; correctness of the `reserved` running total depends on every Reserve having an equal and opposite ReleaseReservation or Commit.

- FR-008: The `Commit` movement MUST decrease `reserved` and increase `committed`; `on_hand` MUST remain unchanged.
  Why: Commit signals payment confirmation but not physical dispatch. `on_hand` changes only when units leave or arrive physically.

- FR-009: The `ReleaseCommitment` movement MUST decrease `committed`; `on_hand` and `reserved` MUST remain unchanged.
  Why: Order cancellation after commit must free `committed` stock without creating phantom `on_hand` entries.

- FR-010: The `PosSale` movement MUST decrease `on_hand`. When fulfilling a committed line it MUST also decrease `committed` in the same projection step.
  Why: A sale is a physical departure. Committed stock is consumed at the moment of sale; leaving `committed` positive after the sale would inflate the frozen quantity.

- FR-011: The `SaleShipment` movement MUST decrease `on_hand` and MUST decrease `committed` by the same quantity.
  Why: Warehouse shipments fulfill committed orders; both physical departure and the commitment must be settled together.

- FR-012: After every projection step, if any balance field is negative the write MUST be rolled back and a negative-balance error returned.
  Why: The `first_negative` tripwire from the prior Rust design is the last line of defense; no field may silently go negative through any combination of movements.

- FR-013: Reservation creation MUST require an idempotency key scoped to the tenant.
  Why: Cart services and POS terminals retry on network failure; without idempotency a retry creates a double hold.

- FR-014: Retrying reservation creation with the same key and payload MUST return the original reservation.
  Why: Idempotent retry is the safe path after a timeout; it must not block the cashier or fail the cart.

- FR-015: Retrying reservation creation with the same key and a different payload MUST return 409 with `inventory.idempotency_conflict`.
  Why: Silently accepting a changed payload would let a caller mutate an existing hold by changing its quantity.

- FR-016: A reservation MUST expose an `expires_at` nullable timestamp. A reservation is expired when `state = pending AND expires_at IS NOT NULL AND expires_at <= now()`.
  Why: Without time-bounded holds, every abandoned cart permanently freezes stock.

- FR-017: Committing an expired reservation MUST be rejected with `inventory.reservation_expired` even if the reaper has not yet run.
  Why: The reaper may lag; correctness must not depend on its timeliness. The expiry check is a predicate on `expires_at`, not on the `expired` state flag.

- FR-018: The reaper artisan command MUST process expired reservations in batches and MUST use a row lock (`lockForUpdate`) per batch row to avoid racing with a concurrent commit attempt.
  Why: Without a lock, the reaper and a checkout commit can both read a pending reservation and both try to transition it, leaving a duplicate ReleaseReservation ledger entry.

- FR-019: The reaper MUST be idempotent: reaping a reservation that was already released or expired by another path MUST skip it.
  Why: Crash recovery and re-running the command must not produce duplicate ledger entries.

- FR-020: The POS scan endpoint MUST return `on_hand`, `available`, and `reserved` without writing any ledger entry.
  Why: A read-only check must not pollute the ledger; cashiers scan frequently and the ledger must not grow with scan events.

- FR-021: The POS quick-sale endpoint MUST acquire a `lockForUpdate` on the balance row inside the same transaction that writes the `PosSale` ledger entry.
  Why: Concurrent quick sales on the same hot row (common at a busy till) would both read available > 0 without a lock.

- FR-022: The POS cart-commit endpoint MUST execute all lines — including any Commit + PosSale pairs and any quick-sale deductions — in a single database transaction under one idempotency key.
  Why: A partial cart completion leaves `reserved` and `on_hand` in an inconsistent state; atomicity is required.

- FR-023: The balance read endpoint MUST expose `reserved`, `committed`, and `available` fields in the response.
  Why: M001 balance reads returned these columns as zero placeholders; now they carry live data and downstream systems depend on them.

- FR-024: Movement types `Reserve`, `ReleaseReservation`, `Commit`, `ReleaseCommitment`, `PosSale`, and `SaleShipment` MUST be added to the `movement_type` enum and supported by the balance projector.
  Why: The M001 projector deferred these types; without them the new ledger entries cannot be applied to the balance.

- FR-025: The system MUST record actor attribution on every reservation creation and every lifecycle transition ledger entry.
  Why: Audit requirements and the M001 invariant that every stock write records an actor.

- FR-026: API errors for reservation flows MUST use consistent machine-readable codes: `inventory.insufficient_available`, `inventory.reservation_not_pending`, `inventory.reservation_expired`, `inventory.reservation_already_terminal`, `inventory.idempotency_conflict`.
  Why: Calling systems (POS firmware, cart services) need stable codes to distinguish retryable states from terminal errors without string parsing.

- FR-027: Database migrations for this milestone MUST be SQLite-portable for test execution.
  Why: The M001 commitment to SQLite-portable tests continues; CI must not require Postgres.

- FR-028: All domain timestamps MUST be stored in UTC.
  Why: Consistent with M001 FR-027; timezone-aware expiry comparisons must not depend on server locale.

## Non-Functional Requirements

- NFR-001: Reservation creation and commitment must be testable without HTTP by calling service classes directly.
- NFR-002: Controllers must delegate all business logic to services or actions; no domain rules in HTTP layer.
- NFR-003: The reaper artisan command must complete a batch pass in a time proportional to the number of expired reservations, not the total reservation count.
- NFR-004: The reaper correctness guarantee must not require the reaper to have run recently; checkout paths must check expiry independently.
- NFR-005: SQLite write serialization is accepted as the test-time concurrency model; production-grade Postgres advisory locks are deferred to Milestone 007.
- NFR-006: No new frontend dependencies are introduced.
- NFR-007: The implementation should favor Laravel conventions over custom framework code.

## Key Entities

- Reservation: a soft hold on a quantity of stock for a specific tenant, SKU, and location, with an optional expiry and a typed source.
- ReservationSource: the origin context of a reservation (cart, pos, order_hold, transfer_hold) represented as `source_kind` string and `source_data` JSON.
- Reserve ledger entry: movement that increases `reserved` and decreases `available`.
- ReleaseReservation ledger entry: movement that decreases `reserved` and increases `available`.
- Commit ledger entry: movement that decreases `reserved` and increases `committed`.
- ReleaseCommitment ledger entry: movement that decreases `committed`.
- PosSale ledger entry: physical departure from `on_hand`; decreases `committed` if fulfilling a committed line.
- SaleShipment ledger entry: physical departure from `on_hand` and `committed` simultaneously.
- Reaper command: artisan command that scans for expired pending reservations and issues ReleaseReservation entries.

## Edge Cases

- Reserve more than available.
- Reserve exactly the available amount (boundary case).
- Reserve when `available` is zero.
- Commit a reservation that has not yet expired but `expires_at` is within the same second.
- Commit an already-released reservation.
- Commit an already-committed reservation.
- Release an already-released reservation.
- Release an already-expired reservation.
- Reaper races with a concurrent commit: reaper reads pending, commit wins the lock, reaper must skip.
- Reaper races with a concurrent release: same skip logic.
- Duplicate idempotency key on reservation creation with identical payload.
- Duplicate idempotency key on reservation creation with different quantity.
- POS quick sale when available is exactly 1 and two concurrent requests arrive.
- Cart commit with one line having a reservation and one line without.
- Cart commit where the reservation was expired between the reserve call and the commit call.
- SaleShipment where `committed` is less than the shipment quantity (partial fulfillment scenario).
- Zero-quantity reservation request.
- Reservation with no `expires_at` (holds indefinitely until explicitly released).

## Assumptions

- M001 is complete and stable before this milestone begins.
- The `inventory_balances` table already has `reserved` and `committed` columns from M001 (they were modeled and default to zero).
- The `movement_type` column on `stock_ledger_entries` is a string enum; new values are added by extending the PHP enum, not by altering the column type.
- A default expiry window (e.g. 15 minutes for cart reservations) can be set in config and overridden per request.
- The reaper command is registered as a scheduled task in `app/Console/Kernel.php` or the Laravel scheduler, but scheduling frequency is an operator concern, not a spec concern.
- SQLite does not support partial indexes; the reaper scan index is Postgres-only and the Laravel migration skips it on SQLite using a driver check or raw statement guard.
- `safety_stock` and `quality_control` fields are read from the balance row; setting them is out of scope for this milestone.

## Dependencies

- Milestone 001 (Core Truth + Shadow Parity): ledger, balance projection, idempotency, actor, tenant, and SKU/location models.
- PHP 8.3.
- Laravel 13.
- Pest 4 with Laravel plugin.

## Success Metrics

- All M002 automated tests pass alongside all M001 tests.
- Over-reservation is impossible: no test fixture can produce a negative `available` through the service layer.
- Expiry logic does not depend on reaper timeliness: a unit test can demonstrate that an expired reservation is rejected at commit time without the reaper having run.
- Replay verification (M001 artisan command) still produces zero mismatches when M002 movements are present in the ledger.
- POS quick-sale and cart-commit tests exercise the `lockForUpdate` path.
