# Implementation Plan: Core Truth + Shadow Parity

Status: Draft
Spec: `spec.md`
Milestone: `milestone.md`

## Summary

Implement inventory foundations in the current Laravel application. The implementation should create a small, well-tested domain layer for ledger writes, balance projection, opening balance import, balance reads, audit reads, replay verification, and legacy snapshot parity.

## Technical Context

- Runtime: PHP 8.3.
- Framework: Laravel 13.
- Test runner: Pest.
- Frontend: Blade, Vite, Tailwind. No frontend work is required for M1.
- Current database posture: default Laravel migrations only; tests use SQLite in memory.
- API posture: no `routes/api.php` exists yet.
- Auth posture: no login scaffold exists. Use a simple internal API key middleware for M1.

## Constitution Gates

The implementation must satisfy these gates before work moves to the next milestone:

- Ledger is the source of truth.
- Balances are projections and can be rebuilt.
- Every stock write has an idempotency key.
- No stock write may make on-hand balance negative.
- Every stock write records actor and reason context where required.
- Tenant id is present on every inventory table and query.
- Legacy parity is read-only against current inventory state.
- No storefront sync, reservation, transfer, or checkout behavior enters this milestone.

## Proposed Structure

```text
app/
  Console/Commands/InventoryReplayVerify.php
  Console/Commands/InventoryParityVerify.php
  Enums/Inventory/
  Http/Controllers/Api/Inventory/
  Http/Middleware/InventoryApiKey.php
  Http/Requests/Inventory/
  Models/Inventory/
  Services/Inventory/
config/
  inventory.php
database/
  factories/Inventory/
  migrations/
  seeders/InventorySeeder.php
routes/
  api.php
tests/
  Feature/Inventory/
  Unit/Inventory/
```

## API Routing Plan

1. Create `routes/api.php`.
2. Register it from `bootstrap/app.php` using Laravel routing configuration.
3. Group M1 endpoints under `/api/inventory`.
4. Apply middleware for tenant resolution and internal API key authentication.

## Auth Plan

Use an M1-only internal API key:

- Config key: `inventory.api_key`.
- Env var: `INVENTORY_API_KEY`.
- Header: `X-Inventory-Api-Key`.
- Tenant header: `X-Tenant-Code`.

This keeps the API testable without adding Sanctum, Breeze, or a user auth UI. Full auth and role administration can be introduced later.

## Database Plan

Create migrations for:

- `tenants`
- `inventory_actors`
- `skus`
- `locations`
- `stock_ledger_entries`
- `inventory_balances`
- `legacy_stock_snapshots`
- `legacy_stock_snapshot_lines`
- `inventory_drift_reports`
- `inventory_drift_lines`

Use integer quantities for M1. Avoid database-specific generated columns and triggers so the test suite remains SQLite-compatible.

## Domain Services

- `LedgerWriter`: validates and appends ledger entries in a database transaction.
- `BalanceProjector`: applies accepted ledger deltas to `inventory_balances`.
- `SellableQuantity`: calculates sellable stock from balance fields.
- `OpeningBalanceImporter`: maps import rows to opening balance ledger entries.
- `LegacySnapshotImporter`: stores legacy reference rows without mutating balances.
- `LegacyParityVerifier`: compares current balances against a snapshot.
- `ReplayVerifier`: rebuilds balances from ledger entries and reports mismatches.
- `InventoryPayloadHasher`: detects idempotency key reuse with different payloads.

## Movement Types

M1 must support:

- `opening_balance`
- `receipt`
- `adjustment_in`
- `adjustment_out`
- `damage`
- `loss`
- `correction`

Reservations, transfers, and channel sync movement types are deferred.

## Phases

### Phase 0: Documentation and Guardrails

Create the spec packet, confirm current repo state, and avoid touching unrelated deleted Rust files.

### Phase 1: Laravel Foundation

Add config, API routing, middleware, test helpers, and inventory namespaces.

### Phase 2: Schema and Models

Add inventory migrations, Eloquent models, factories, seeders, enums, and indexes.

### Phase 3: Ledger and Projection

Implement the ledger write path, idempotency, balance projection, negative-stock rejection, and sellable calculation.

### Phase 4: API and Commands

Expose receipt, adjustment, opening import, balance read, ledger read, replay verify, snapshot import, and parity verify flows.

### Phase 5: Tests and Hardening

Add unit, feature, command, and integration-style tests. Run format, tests, and build verification.

## Testing Plan

- Unit tests for sellable quantity and payload hashing.
- Unit tests for movement validation.
- Feature tests for each write endpoint.
- Feature tests for idempotency retry and conflict.
- Feature tests for balance and ledger filters.
- Command tests for replay verification.
- Feature or service tests for legacy snapshot parity.
- Migration tests through `RefreshDatabase`.

## Verification Commands

Run after implementation:

```bash
vendor/bin/pint
php artisan test
npm run build
```

If dependencies are changed:

```bash
composer validate
npm ls
```

## Risks and Mitigations

- Risk: The current repo has a large dirty rewrite from Rust to Laravel.
  Mitigation: Keep M1 edits scoped to Laravel files and new `specs/` docs.
- Risk: Concurrency semantics differ across SQLite, MySQL, and Postgres.
  Mitigation: Use transactions and unique constraints in M1; introduce stronger database-specific locking in a later production hardening milestone.
- Risk: Legacy data has SKU/location mismatches.
  Mitigation: Store failed snapshot lines and classify drift explicitly.
- Risk: Direct balance mutation bypasses the ledger.
  Mitigation: Keep balance writes inside services and cover replay verification in tests.

## Exit Review

M1 is complete when:

- All tasks in `tasks.md` are complete.
- API contract examples work in tests.
- Replay verification proves balances are rebuildable.
- Legacy parity reports are durable.
- M2 scope can start without changing M1 ledger semantics.
