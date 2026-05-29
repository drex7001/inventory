# Implementation Plan: Production Hardening + Cutover

Status: Draft
Spec: `spec.md`
Milestone: `milestone.md`

## Summary

Harden the Laravel inventory service for production operation and execute the
staged cutover process. Implementation proceeds in three macro phases:

1. **Hardening** — RLS, advisory locks, outbox SKIP LOCKED, per-tenant auth.
2. **Connector + Observability** — Live legacy MySQL connector, health and
   readiness endpoints, metrics.
3. **Cutover** — Cutover state machine, dual-write adapter, gate enforcement,
   rollback path.

All phases depend on M001–M006 being stable. Do not begin M007 implementation
until M001–M006 tests pass without modification.

## Technical Context

- Runtime: PHP 8.3.
- Framework: Laravel 13.
- Test runner: Pest 4 with Laravel plugin.
- Database (test): SQLite in-memory, unchanged from M001–M006.
- Database (staging/production): Postgres 15.
- A separate Postgres CI lane runs `@group postgres` tests.
- Legacy database: MySQL 5.7+, read-only connection for the live connector,
  optionally a write connection for the dual-write adapter (see research.md).
- Auth: M001 shared API key in grace-period alongside new per-tenant keys.

## Portability Constitution

The SQLite test suite must continue to run. Every Postgres-specific feature in
M007 is guarded as follows:

```php
// In every Postgres-specific migration:
if (DB::getDriverName() !== 'pgsql') {
    return; // No-op on SQLite. Migration recorded as run.
}
// ... Postgres DDL ...
```

Tests that exercise RLS or advisory lock behavior are annotated:

```php
#[Group('postgres')]
test('rls blocks cross-tenant reads', function () { ... });
```

The fast SQLite suite runs `php artisan test --exclude-group postgres`.
The Postgres CI lane runs `php artisan test` (all groups).

## Proposed Structure (new and modified files)

```text
app/
  Console/Commands/Inventory/
    RunLegacyConnector.php          -- scheduled live parity run
    AdvanceCutover.php              -- artisan wrapper for cutover steps
  Http/Controllers/Api/Inventory/
    ApiKeyController.php
    RoleController.php
    CutoverController.php
    HealthController.php
    MetricsController.php
  Http/Middleware/
    InventoryApiKey.php             -- updated: per-tenant key + grace period
    InventorySetTenantContext.php   -- new: SET LOCAL app.tenant_id
  Models/Inventory/
    ApiKey.php
    InventoryRole.php
    UserInventoryRole.php
    CutoverPhase.php
    CutoverEvent.php
    CutoverSkuOverride.php
    LegacyConnectorRun.php
  Services/Inventory/
    ApiKeyService.php
    RoleService.php
    CutoverService.php
    LegacyConnectorService.php
    AdvisoryLockService.php         -- wraps inv_lock_balance, no-op on SQLite
    OutboxDrainService.php          -- updated: FOR UPDATE SKIP LOCKED
database/
  migrations/
    2026_07_01_000001_add_api_keys_scopes_table.php
    2026_07_01_000002_add_inventory_roles_table.php
    2026_07_01_000003_add_user_inventory_roles_table.php
    2026_07_01_000004_add_cutover_phases_table.php
    2026_07_01_000005_add_cutover_sku_overrides_table.php
    2026_07_01_000006_add_cutover_events_table.php
    2026_07_01_000007_add_legacy_connector_runs_table.php
    2026_07_01_000008_enable_rls_pg.php          -- Postgres only (driver guard)
    2026_07_01_000009_advisory_lock_helpers_pg.php  -- Postgres only
    2026_07_01_000010_m001_m006_index_review.php -- index additions
routes/
  api.php                           -- updated: new route groups
tests/
  Feature/Inventory/
    RlsTest.php                     -- @group postgres
    AdvisoryLockTest.php            -- @group postgres
    ApiKeyTest.php
    RoleTest.php
    CutoverTest.php
    LegacyConnectorTest.php
    HealthTest.php
    MetricsTest.php
  Unit/Inventory/
    CutoverGateTest.php
    AdvisoryLockServiceTest.php
```

## API Routing Plan

All new routes are added under the existing `/api/inventory` prefix:

- `GET /api/inventory/health/live`
- `GET /api/inventory/health/ready`
- `GET /api/inventory/metrics`
- `POST /api/inventory/api-keys`
- `GET /api/inventory/api-keys`
- `DELETE /api/inventory/api-keys/{key}`
- `GET /api/inventory/roles`
- `POST /api/inventory/roles/{role}/assign`
- `DELETE /api/inventory/roles/{role}/revoke/{user}`
- `GET /api/inventory/cutover/status`
- `POST /api/inventory/cutover/advance`
- `POST /api/inventory/cutover/rollback`
- `GET /api/inventory/cutover/events`
- `GET /api/inventory/legacy-connector/runs`
- `POST /api/inventory/legacy-connector/run`

## Auth Plan

**Grace period dual-auth:**

During the grace period (`INVENTORY_API_KEY_GRACE_PERIOD_ENDS` env var), the
`InventoryApiKey` middleware accepts either:

1. A per-tenant key in `X-Inventory-Api-Key` (new format: `inv_XXXXXXXX...`).
2. The legacy shared key from `inventory.api_key` config (old format).

After the grace period end date passes, only per-tenant keys are accepted.

**Scope enforcement:**

Each route is tagged with a required scope. The middleware checks that the
resolved key's scopes include the required scope, or rejects with `403`.

**User-session auth:**

For human-operated endpoints (role assignment, cutover advance), the request may
carry either a per-tenant API key with the required scope, or a Laravel
Sanctum/session-based user credential with an inventory role that grants the
required scope. M007 does not add a new auth scaffold; it extends whatever auth
mechanism is in use by the application for user sessions.

## Database Plan (new migrations)

SQLite-portable migrations (normal Laravel migrations, run in all environments):

1. `api_keys` table.
2. `inventory_roles` table + seeder for the five named roles.
3. `user_inventory_roles` table.
4. `cutover_phases` table.
5. `cutover_sku_overrides` table.
6. `cutover_events` table.
7. `legacy_connector_runs` table.
8. Index additions (M001–M006 index review).

Postgres-only migrations (driver-guarded, no-op on SQLite):

9. RLS enablement on all domain tables.
10. `inv_lock_key` and `inv_lock_balance` function creation.

## Domain Services

- `AdvisoryLockService`: calls `inv_lock_balance` on Postgres; is a no-op on
  SQLite. Injected into `LedgerWriter` and the reservation write path.
- `ApiKeyService`: creates, lists, and revokes `api_keys` rows. Returns raw key
  only on creation.
- `RoleService`: assigns and revokes `user_inventory_roles` rows. Resolves
  effective scopes for a (tenant, user) pair.
- `CutoverService`: advances and rolls back `cutover_phases`. Enforces the
  seven-day gate by reading `inventory_drift_reports` created by the live
  connector. Records every state change in `cutover_events`.
- `LegacyConnectorService`: opens a read-only MySQL connection to the legacy
  database, reads `stock_availability`, produces parity rows using the M001
  `LegacyParityVerifier`, and records a `legacy_connector_runs` row.
- `OutboxDrainService`: updated to use `FOR UPDATE SKIP LOCKED` on Postgres;
  portable fallback for SQLite tests uses the existing drain logic without
  `SKIP LOCKED` (SQLite does not support this syntax).

## Phases

### Phase 0: Pre-conditions and Planning

Confirm M001–M006 tests pass. Review all tables for missing tenant indexes
and add them before enabling RLS.

### Phase 1: Database Hardening

Add portable migrations for new tables. Add Postgres-specific migrations for
RLS and advisory lock functions. Verify SQLite suite still passes after
adding driver-guarded migrations.

### Phase 2: Authentication and Authorization

Implement `api_keys` table, `ApiKeyService`, updated middleware with grace
period, scope enforcement. Implement role tables and `RoleService`.

### Phase 3: Cutover State Machine

Implement `cutover_phases`, `cutover_events`, `CutoverService`. Implement gate
check logic (seven-day query over `inventory_drift_reports`). Implement cutover
advance and rollback endpoints.

### Phase 4: Live Legacy Connector

Implement `LegacyConnectorService` with read-only MySQL connection. Wire to the
M001 `LegacyParityVerifier`. Add scheduled command. Add `legacy_connector_runs`
logging. Handle connector-unavailable gracefully.

### Phase 5: Observability

Add health/live and health/ready endpoints. Add metrics endpoint. Verify
alerting thresholds are documented in runbooks.

### Phase 6: Advisory Locks and Outbox SKIP LOCKED

Update `LedgerWriter` and reservation write path to call `AdvisoryLockService`.
Update outbox drain to use `FOR UPDATE SKIP LOCKED` on Postgres. Add contention
test in `@group postgres`.

### Phase 7: Tests and Hardening

Add all feature and unit tests. Run SQLite suite. Run Postgres CI lane. Fix
any issues. Run format check.

## Testing Plan

- Unit tests for `CutoverService` gate logic (no database, use stubs for drift
  reports).
- Unit tests for `AdvisoryLockService` driver guard (SQLite path is a no-op).
- Feature tests for `ApiKeyController` (create, list, revoke, grace period).
- Feature tests for `RoleController` (assign, revoke, scope resolution).
- Feature tests for `CutoverController` (status, advance blocked by gate, advance
  after gate, rollback, duplicate advance idempotency).
- Feature tests for `HealthController` (live: always 200; ready: 200 on healthy,
  503 on DB failure).
- Feature tests for `MetricsController`.
- `@group postgres` test: RLS blocks cross-tenant reads on `inventory_balances`.
- `@group postgres` test: advisory lock serializes concurrent balance writes.
- `@group postgres` test: outbox drain with `FOR UPDATE SKIP LOCKED` does not
  block on locked rows.
- Integration test for `LegacyConnectorService` using a SQLite stub of the
  legacy MySQL schema (avoids requiring a live MySQL in CI; validates row
  parsing logic).

## Verification Commands

After implementation:

```bash
vendor/bin/pint
php artisan test --exclude-group postgres
php artisan test --group postgres  # requires Postgres DB_CONNECTION
php artisan test                   # full suite on Postgres CI lane
npm run build
```

## Risks and Mitigations

- Risk: RLS misconfiguration silently hides legitimate rows instead of raising an
  error.
  Mitigation: The RLS Pest test asserts that rows ARE visible after `SET LOCAL
  app.tenant_id`; the absence of rows after a failed SET LOCAL is also asserted.
- Risk: Advisory lock deadlock under concurrent writes with multiple SKUs.
  Mitigation: Always acquire locks in a canonical order (sorted by `sku_id`
  then `location_id`); document this requirement in `AdvisoryLockService`.
- Risk: Legacy MySQL connector is too slow for a 15-minute parity interval at
  full table scan.
  Mitigation: The connector reads only rows modified since the last run using
  `WHERE updated_at > ?`; add a `(warehouse_code, updated_at)` index hint if
  the legacy MySQL table supports it.
- Risk: Grace period end date causes a mass simultaneous failure of all
  integrations if teams don't rotate keys.
  Mitigation: Log a warning for every request using the legacy shared key after
  a configurable warning date before the hard cutoff.
- Risk: Dual-write increases write latency beyond POS tolerance.
  Mitigation: The legacy MySQL write is async if the legacy system supports it;
  measure latency in staging with dual-write active before advancing any tenant.

## Exit Review

M007 is complete when:

- All tasks in `tasks.md` are complete.
- The Postgres CI lane passes.
- The SQLite domain suite passes without modification.
- RLS, advisory locks, and per-tenant auth are verified in staging.
- The live legacy connector produces drift reports in staging.
- At least one tenant has completed the full `shadow → dual_write → primary`
  path in staging.
- The production cutover runbook is written and reviewed.
- M001–M006 behavior is unchanged (no regression in earlier milestone tests).
