# Implementation Plan: Reservations + Checkout Safety

Status: Draft
Spec: `spec.md`
Milestone: `milestone.md`
Depends on: Milestone 001

## Summary

Extend the M001 Laravel inventory service with reservation lifecycle management, six new movement types, an expiry reaper command, and POS checkout endpoints. All changes build on M001 domain services without modifying M001 migration files, existing movement types, or balance projection logic for existing types.

## Technical Context

- Runtime: PHP 8.3.
- Framework: Laravel 13.
- Test runner: Pest 4.
- Database posture: SQLite in tests; MySQL or Postgres in production. Migrations must remain SQLite-portable.
- Auth posture: M001 internal API key middleware continues to apply to all M002 routes.
- Concurrency posture: `lockForUpdate` on the `inventory_balances` row inside a database transaction. Postgres advisory locks are deferred to Milestone 007.

## Constitution Gates

The implementation must satisfy these gates before work moves to the next milestone:

- No reservation creation may bypass the `lockForUpdate` on the balance row.
- No write may produce a negative `available` balance.
- Every reservation lifecycle transition writes a corresponding ledger entry in the same transaction.
- Expired reservation rejection does not depend on the reaper having run.
- The M001 replay verifier still passes after M002 movements are in the ledger.
- No changes are made to M001 migration files, M001 tests, or M001 service method signatures.

## Proposed Structure

New files and directories:

```text
app/
  Console/Commands/InventoryReapReservations.php
  Enums/Inventory/ReservationState.php
  Enums/Inventory/ReservationSourceKind.php
  Http/Controllers/Api/Inventory/ReservationController.php
  Http/Controllers/Api/Inventory/PosController.php
  Http/Requests/Inventory/CreateReservationRequest.php
  Http/Requests/Inventory/CommitReservationRequest.php
  Http/Requests/Inventory/ReleaseReservationRequest.php
  Http/Requests/Inventory/PosQuickSaleRequest.php
  Http/Requests/Inventory/PosCartCommitRequest.php
  Http/Requests/Inventory/PosScanRequest.php
  Models/Inventory/Reservation.php
  Services/Inventory/ReservationService.php
  Services/Inventory/PosService.php
  Services/Inventory/ReservationReaper.php
database/
  factories/Inventory/ReservationFactory.php
  migrations/<timestamp>_create_reservations_table.php
routes/
  api.php  (new route group appended; file was created in M001)
tests/
  Feature/Inventory/ReservationTest.php
  Feature/Inventory/PosTest.php
  Feature/Inventory/ReservationReaperTest.php
  Unit/Inventory/ReservationExpiryTest.php
  Unit/Inventory/BalanceProjectorReservationTest.php
```

Modified files (M001 files that require extension, not rewrite):

```text
app/Enums/Inventory/MovementType.php          — add six new cases
app/Services/Inventory/BalanceProjector.php   — add projection rules for new movement types
```

## API Routing Plan

Append to the existing M001 route group in `routes/api.php`:

```text
POST   /api/inventory/reservations
GET    /api/inventory/reservations
POST   /api/inventory/reservations/{reservation}/commit
POST   /api/inventory/reservations/{reservation}/release
POST   /api/inventory/pos/scan
POST   /api/inventory/pos/sales
POST   /api/inventory/pos/cart-commit
```

The M001 middleware (API key, tenant resolution) applies to all routes.

## Database Plan

One new migration:

- `reservations`: lifecycle table with idempotency key, source kind/data, expires_at, and state.

No modifications to M001 migration files.

The `inventory_balances` table already has `reserved` and `committed` columns from M001. No balance migration is required. The `movement_type` enum is a PHP enum backed by a string column; adding new cases requires no DDL change.

Partial indexes (e.g. reaper scan index `WHERE state = 'pending'`) are guarded with a driver check so they are skipped on SQLite and applied on Postgres.

## Domain Services

- `ReservationService`: handles creation (with idempotency and lockForUpdate), commit, and release. Delegates balance writes to M001 `LedgerWriter` and `BalanceProjector`.
- `PosService`: handles scan, quick-sale, and cart-commit flows. Uses `lockForUpdate` on balance rows and delegates ledger writes to M001 `LedgerWriter`.
- `ReservationReaper`: called by the artisan command; processes expired pending reservations in configurable batches using `lockForUpdate` per row.

## Movement Type Extension

Add to `app/Enums/Inventory/MovementType.php`:

- `Reserve`
- `ReleaseReservation`
- `Commit`
- `ReleaseCommitment`
- `PosSale`
- `SaleShipment`

Add projection rules to `BalanceProjector` for each:

- `Reserve`: `reserved += qty`; recompute available; reject if negative.
- `ReleaseReservation`: `reserved -= qty`; recompute available; reject if negative.
- `Commit`: `reserved -= qty; committed += qty`; recompute available; reject if negative.
- `ReleaseCommitment`: `committed -= qty`; recompute available; reject if negative.
- `PosSale`: `on_hand -= qty`; if fulfilling committed: `committed -= qty`; recompute available; reject if negative.
- `SaleShipment`: `on_hand -= qty; committed -= qty`; recompute available; reject if negative.

## Reaper Design

The `InventoryReapReservations` artisan command:

1. Queries `reservations` where `state = pending AND expires_at <= now()` in batches (default 100, configurable).
2. For each row, opens a transaction, calls `lockForUpdate` on that reservation row, re-checks the state (it may have been committed or released since the query), and skips if no longer pending.
3. Writes a `ReleaseReservation` ledger entry via `LedgerWriter`.
4. Updates the reservation state to `expired`.
5. Commits the transaction.
6. Reports total reaped count to the console.

The command is registered in the Laravel scheduler. Scheduling frequency is operator-defined in `app/Console/Kernel.php`.

## Phases

### Phase 0: Extension of M001 Foundation

Add new movement type cases and projection rules. All M001 tests must still pass.

### Phase 1: Reservations Schema and Model

Create the `reservations` migration, the `Reservation` Eloquent model, enums, and factory.

### Phase 2: Reservation Service and Idempotency

Implement `ReservationService` with create, commit, and release operations. Cover idempotency, expiry checks, and negative-balance rejection.

### Phase 3: Reaper Command

Implement `ReservationReaper` and the artisan command. Cover batch processing, skip-if-not-pending, and idempotency.

### Phase 4: POS Service and Endpoints

Implement `PosService` with scan, quick-sale, and cart-commit. Cover lockForUpdate and multi-line atomicity.

### Phase 5: API Controllers and Routes

Wire controllers, requests, and routes. Ensure error envelope matches M001 format.

### Phase 6: Tests and Hardening

Write feature tests for every acceptance criterion and edge case listed in spec.md. Verify M001 replay still passes.

## Testing Plan

- Unit tests for the `is_expired` predicate in isolation.
- Unit tests for each new projection rule in `BalanceProjector`.
- Feature tests for reservation creation, idempotency retry, idempotency conflict.
- Feature tests for insufficient available rejection.
- Feature tests for commit happy path, commit expired, commit not-pending.
- Feature tests for release pending, release committed, release terminal.
- Feature tests for reaper: expired reservations reaped, already-terminal skipped.
- Feature tests for POS scan: found, not found.
- Feature tests for POS quick sale: success, insufficient, idempotent retry.
- Feature tests for POS cart-commit: reservation line + quick-sale line, expired reservation.
- Feature test asserting M001 replay verification still passes after M002 movements.
- Concurrent write coverage: two simultaneous quick-sale requests for the last unit — one must fail.

## Verification Commands

Run after implementation:

```bash
vendor/bin/pint
php artisan test
npm run build
```

If Composer metadata changed:

```bash
composer validate
```

## Risks and Mitigations

- Risk: Extending `BalanceProjector` could silently change M001 projection behavior.
  Mitigation: Only add new cases to the match/switch; never modify existing cases. M001 unit tests catch any regression.
- Risk: SQLite does not support partial indexes (`WHERE` clause on `CREATE INDEX`).
  Mitigation: Guard Postgres-only index statements with a `DB::getDriverName()` check or wrap in a raw statement that is only executed outside SQLite tests.
- Risk: Reaper and commit racing on the same reservation row.
  Mitigation: Both paths use `lockForUpdate` on the reservation row and re-check state after acquiring the lock.
- Risk: `SaleShipment` where `committed` is less than the sale quantity.
  Mitigation: The negative-balance tripwire rejects it; `committed` cannot go below zero.

## Exit Review

M002 is complete when:

- All tasks in `tasks.md` are complete.
- `php artisan test` passes including all M001 tests.
- Replay verification produces zero mismatches with M002 movements present.
- Concurrent quick-sale test demonstrates exactly one success and one rejection.
- M003 (Transfers) scope can start without changing M002 reservation or balance semantics.
