# Implementation Plan: Storefront Sync Outbox

Status: Draft
Spec: `spec.md`
Milestone: `milestone.md`

## Summary

Extend the existing Laravel inventory service with a transactional outbox that connects every qualifying ledger write to outbound channel adapters. Implementation proceeds in eight phases: schema and migrations, domain models and enums, outbox emit inside `LedgerWriter`, channel adapter interface and concrete skeletons, drain worker, reconciliation command, operational API endpoints, and test hardening.

## Technical Context

- Runtime: PHP 8.3, Laravel 13, Pest 4.
- Database: SQLite for tests, Postgres in production.
- M001 foundation: `LedgerWriter`, `BalanceProjector`, tenant/SKU/location/ledger migrations.
- M004 foundation: `storefronts`, `storefront_locations`, `channel_inventory_policies` tables; `compute_display_quantity` service; `DisplayQuantity` value object.
- Entry assumption: M004 is complete and all M001/M004 tests pass before M005 implementation starts.

## Constitution Gates

- Every outbox emit must be atomic with its ledger write.
- No network call may occur inside a database transaction.
- Channel credentials must never appear in logs.
- Dead-lettered rows must be surfaced, not silently dropped.
- Worker logic must be testable without real channel adapters.
- SQLite must remain the test database; no `FOR UPDATE SKIP LOCKED` in test paths.
- All timestamps are UTC.

## Proposed Structure

```text
app/
  Console/Commands/Inventory/
    OutboxDrain.php
    OutboxReconcile.php
  Enums/Inventory/
    OutboxStatus.php
    ChannelKind.php
    ChannelError.php
  Http/Controllers/Api/Inventory/
    OutboxController.php
    OutboxRetryController.php
    StorefrontReconcileController.php
  Http/Requests/Inventory/
    OutboxIndexRequest.php
    StorefrontReconcileRequest.php
  Models/Inventory/
    InventoryOutbox.php
    OutboxResponse.php
    ReconciliationRun.php
    ReconciliationLine.php
  Services/Inventory/
    OutboxEmitter.php
    OutboxClaimer.php
    OutboxDispatcher.php
    ReconciliationService.php
  Adapters/Inventory/
    ChannelAdapterInterface.php
    ShopifyAdapter.php
    DarazAdapter.php
    WooCommerceAdapter.php
    ManualAdapter.php
    PosAdapter.php
    FakeChannelAdapter.php
database/
  migrations/
    YYYY_create_inventory_outbox_table.php
    YYYY_create_outbox_responses_table.php
    YYYY_create_reconciliation_runs_table.php
    YYYY_create_reconciliation_lines_table.php
  factories/Inventory/
    InventoryOutboxFactory.php
    OutboxResponseFactory.php
    ReconciliationRunFactory.php
tests/
  Feature/Inventory/
    OutboxEmitTest.php
    OutboxDrainTest.php
    OutboxReconcileTest.php
    OutboxApiTest.php
  Unit/Inventory/
    OutboxClaimerTest.php
    OutboxDispatcherTest.php
    ChannelAdapterTest.php
```

## API Routing Plan

Add M005 endpoints to the existing `/api/inventory` group in `routes/api.php`:

- `GET  /api/inventory/outbox`
- `GET  /api/inventory/outbox/{id}`
- `POST /api/inventory/outbox/{id}/retry`
- `POST /api/inventory/storefronts/{code}/reconcile`

Apply the same tenant resolution and API key middleware used by M001 endpoints.

## Database Plan

New migrations for M005:

- `inventory_outbox`: transactional outbox rows.
- `outbox_responses`: one row per dispatch attempt.
- `reconciliation_runs`: header for each reconciliation job execution.
- `reconciliation_lines`: row-level comparison results per storefront/SKU.

All migrations must be SQLite-portable. No `FOR UPDATE SKIP LOCKED` index hints or Postgres-specific features in migration files.

## Domain Services

- `OutboxEmitter`: called inside `LedgerWriter`'s transaction. Resolves qualifying storefronts, calls `compute_display_quantity`, and inserts outbox rows. No network I/O.
- `OutboxClaimer`: selects pending rows past `available_after` and applies a `locked_by`/`locked_until` lease. Uses a portable `WHERE locked_until IS NULL OR locked_until < now()` predicate in tests (note M007 for `SKIP LOCKED`).
- `OutboxDispatcher`: maps an outbox row to the correct channel adapter, calls `adjust_inventory` or `set_inventory`, writes the `OutboxResponse`, and advances the row status. Applies exponential backoff on failure and dead-letters on exhaustion.
- `ReconciliationService`: pulls channel-reported quantities via `pull_product_inventory`, compares against `compute_display_quantity`, and emits Set repair outbox rows for divergences.

## Channel Adapter Interface

```php
interface ChannelAdapterInterface
{
    public function kind(): ChannelKind;

    public function adjustInventory(array $adjustments): array;   // InventoryAdjustment[]

    public function setInventory(array $sets): array;             // InventorySet[]

    public function pullProductInventory(string $skuCode): ?int;
}
```

Concrete adapters: `ShopifyAdapter`, `DarazAdapter`, `WooCommerceAdapter`, `ManualAdapter`, `PosAdapter`. All may return a `NotConfigured` error for this milestone; real wiring is an implementation detail. `FakeChannelAdapter` is used in all tests.

## Worker Design

The `OutboxDrain` artisan command runs the claim/dispatch loop:

1. Claim a batch of pending rows past `available_after` using the portable lease query.
2. For each claimed batch, sort by `created_at` ASC per `(storefront_id, sku_id)`.
3. Check for absolute_qty rows: if a `Set` row exists for a `(storefront_id, sku_id)`, mark all older pending `delta` rows as `superseded`.
4. Dispatch each row via the correct adapter.
5. Write `OutboxResponse`.
6. Advance status: `sent`, `failed` (with backoff), or `dead`.
7. Release the lease on `failed` rows (worker updates `locked_by = null` after rescheduling).

The command is schedulable in `routes/console.php` or the Laravel scheduler.

## SQLite Test Strategy

- The claim query uses `WHERE (locked_until IS NULL OR locked_until < ?)` bound to the current time. No `FOR UPDATE SKIP LOCKED`.
- Fake clock: tests inject a Carbon instance or use `Carbon::setTestNow()` to simulate lease expiry and `available_after` windows without sleeping.
- The `FakeChannelAdapter` records all calls and returns configurable success/failure results.
- Each test uses `RefreshDatabase`.
- Document: "In production, replace the claim query with `FOR UPDATE SKIP LOCKED` for concurrency correctness. See M007."

## Phases

### Phase 0: Planning

Read and validate M004 is complete. Confirm `compute_display_quantity` contract is stable.

### Phase 1: Schema and Migrations

Add `inventory_outbox`, `outbox_responses`, `reconciliation_runs`, `reconciliation_lines` migrations. Add enums for `OutboxStatus` and `ChannelKind`.

### Phase 2: Models and Factories

Add Eloquent models, relationships, factories for outbox and reconciliation tables.

### Phase 3: Outbox Emit

Add `OutboxEmitter` and integrate into `LedgerWriter`. Add unit tests for emit gate logic (affects_storefront_qty, manage_stocks, Hidden policy, duplicate idempotency).

### Phase 4: Channel Adapters

Add `ChannelAdapterInterface`, concrete skeletons, and `FakeChannelAdapter`. Add adapter resolution service.

### Phase 5: Drain Worker

Add `OutboxClaimer`, `OutboxDispatcher`, and `OutboxDrain` command. Add tests for claim/dispatch, backoff, dead-letter, supersede, and ordering.

### Phase 6: Reconciliation

Add `ReconciliationService` and `OutboxReconcile` command. Add tests for divergence detection and repair emit.

### Phase 7: Operational API

Add `OutboxController`, `OutboxRetryController`, `StorefrontReconcileController`, requests, and routes. Add API feature tests.

### Phase 8: Hardening

Add `RefreshDatabase` coverage, schema review, formatting pass, and exit review checklist.

## Risks and Mitigations

- Risk: outbox emit adds latency to ledger writes.
  Mitigation: emit is a database row insert, not a network call. Keep `OutboxEmitter` free of I/O.
- Risk: worker and test suite diverge on claim semantics.
  Mitigation: extract claim predicate into a single shared query method; tests inject time via `Carbon::setTestNow`.
- Risk: channel adapter credentials leak into test logs.
  Mitigation: `FakeChannelAdapter` never accepts real credentials; adapters must never log the credentials JSON blob.
- Risk: `FOR UPDATE SKIP LOCKED` confusion between SQLite test and Postgres prod.
  Mitigation: clearly document the divergence point; enforce in code review that no migration or test uses `SKIP LOCKED`.

## Exit Review

M005 is complete when:

- All tasks in `tasks.md` are checked.
- `php artisan test` passes.
- `vendor/bin/pint` is clean.
- Every outbox emit edge case has a passing test.
- Dead-letter and retry tests pass with a fake adapter.
- API contract examples in `contracts/api.md` work in feature tests.
- M006 serial and batch tracking work can start without changing M005 outbox semantics.
