# Tasks: Production Hardening + Cutover

Status: Draft
Spec: `spec.md`
Plan: `plan.md`

## Conventions

- `[P]` means the task can be done in parallel with other tasks in the same
  phase.
- `[PG]` means the task produces or modifies a Postgres-only artifact; it must
  include the driver guard and a `@group postgres` test.
- Each implementation task should include or update tests unless explicitly
  marked as documentation.
- Do not modify any M001–M006 spec files, plan files, or tasks files.
- Do not run pint or tests as part of planning; that is implementation work.

## Phase 0: Pre-conditions

- [ ] T001 Confirm M001–M006 test suites pass without modification before any
       M007 changes are made.
- [ ] T002 Review all M001–M006 migration files for tables that are missing
       `tenant_id` indexes and document them; add index additions to the
       M007 index-review migration.
- [ ] T003 Confirm `DB_CONNECTION`, `DB_DATABASE`, `DB_USERNAME`, and
       `DB_PASSWORD` environment variables are documented for the Postgres CI
       lane in `.env.example`.
- [ ] T004 Confirm that a second Pest configuration file or `--group` filter
       strategy is chosen for the Postgres CI lane and documented in `plan.md`.

## Phase 1: Database Schema (SQLite-portable)

- [ ] T005 Create migration for `api_keys` table with all columns from
       `data-model.md`. Include unique index on `prefix` and partial index
       on `(tenant_id)` where `revoked_at IS NULL`.
- [ ] T006 Create migration for `inventory_roles` table.
- [ ] T007 Create seeder for the five named roles defined in `data-model.md`.
- [ ] T008 Create migration for `user_inventory_roles` table.
- [ ] T009 Create migration for `cutover_phases` table.
- [ ] T010 Create migration for `cutover_sku_overrides` table.
- [ ] T011 Create migration for `cutover_events` table.
- [ ] T012 Create migration for `legacy_connector_runs` table.
- [ ] T013 Create index-review migration for M001–M006 tables (additions from
       `data-model.md` index section).
- [ ] T014 Run `php artisan migrate:fresh` on SQLite; confirm all new migrations
       pass without error.

## Phase 1B: Postgres-Specific Migrations

- [ ] T015 [PG] Create `2026_07_01_000008_enable_rls_pg.php`. Add driver guard.
       Enable RLS on all tables listed in `data-model.md`. Create the
       `tenant_iso` policy on each table. Add special policy for `tenants` table
       using `id` comparand.
- [ ] T016 [PG] Create `2026_07_01_000009_advisory_lock_helpers_pg.php`. Add
       driver guard. Create `inv_lock_key` and `inv_lock_balance` functions
       as specified in `data-model.md`.
- [ ] T017 Verify SQLite suite still passes after adding T015 and T016 (the
       driver guard must prevent any SQLite execution error).

## Phase 2: Models, Enums, Factories

- [ ] T018 [P] Add `App\Models\Inventory\ApiKey` with `isActive()` method and
       `scopes` cast to array.
- [ ] T019 [P] Add `App\Models\Inventory\InventoryRole`.
- [ ] T020 [P] Add `App\Models\Inventory\UserInventoryRole`.
- [ ] T021 [P] Add `App\Models\Inventory\CutoverPhase` with `phase` cast to
       `CutoverPhaseEnum`.
- [ ] T022 [P] Add `App\Models\Inventory\CutoverSkuOverride`.
- [ ] T023 [P] Add `App\Models\Inventory\CutoverEvent`. Mark as read-only in the
       model (no update/delete Eloquent methods exposed).
- [ ] T024 [P] Add `App\Models\Inventory\LegacyConnectorRun`.
- [ ] T025 [P] Add enums: `CutoverPhaseEnum` (`shadow`, `dual_write`, `primary`),
       `CutoverEventTypeEnum`, `ConnectorRunStatusEnum`.
- [ ] T026 [P] Add factories for `ApiKey`, `CutoverPhase`, `CutoverEvent`,
       `LegacyConnectorRun`.

## Phase 3: Authentication and Authorization

- [ ] T027 Add `App\Services\Inventory\ApiKeyService` with `create()`, `list()`,
       `revoke()` methods. `create()` returns the raw key exactly once.
- [ ] T028 Add `App\Services\Inventory\RoleService` with `assign()`, `revoke()`,
       and `effectiveScopesForUser(tenantId, userId)` methods.
- [ ] T029 Update `App\Http\Middleware\InventoryApiKey` to:
       (a) accept per-tenant keys (prefix lookup → hash verify → scope check),
       (b) accept the legacy shared key if the grace period is active,
       (c) reject with `401` if neither matches,
       (d) reject with `403` if the key is valid but the scope is absent.
       Use `INVENTORY_API_KEY_GRACE_PERIOD_ENDS` env var for the cutoff date.
- [ ] T030 Add `App\Http\Middleware\InventorySetTenantContext` that issues
       `DB::statement('SET LOCAL app.tenant_id = ?', [$tenantId->toString()])`
       at the start of every request transaction on Postgres. No-op on SQLite.
- [ ] T031 Register `InventorySetTenantContext` in the inventory route group
       middleware stack after tenant resolution.
- [ ] T032 Add feature tests for `ApiKeyController`:
       create key returns raw secret once; list keys omits secret; revoke key
       returns 204; request with revoked key returns 401; request with
       insufficient scope returns 403; grace period accepts legacy key;
       post-grace-period legacy key rejected.
- [ ] T033 Add feature tests for `RoleController`:
       assign role, revoke role, effective scopes reflect role changes.

## Phase 4: Cutover State Machine

- [ ] T034 Add `App\Services\Inventory\CutoverService` with:
       `status(tenantId)`, `advance(tenantId, actor)`,
       `rollback(tenantId, actor)`, `checkGate(tenantId)` (reads drift reports
       to count consecutive clean business days).
- [ ] T035 Add `CutoverController` with `status`, `advance`, `rollback`, and
       `events` actions.
- [ ] T036 Add routes: `GET /api/inventory/cutover/status`,
       `POST /api/inventory/cutover/advance`,
       `POST /api/inventory/cutover/rollback`,
       `GET /api/inventory/cutover/events`.
- [ ] T037 Add unit tests for `CutoverService`:
       gate not passed blocks advance; gate passed allows advance to dual_write;
       second advance after dual_write requires new gate pass; rollback reverts
       to shadow; duplicate advance is idempotent; gate clock resets after drift.
- [ ] T038 Add feature tests for `CutoverController`:
       advance before gate returns 422 with `inventory.cutover.gate_not_passed`;
       advance after gate returns 200 with new phase; rollback returns 200;
       cutover.events index returns immutable log rows.
- [ ] T039 Add `App\Console\Commands\Inventory\AdvanceCutover` artisan command
       wrapping `CutoverService::advance`.
- [ ] T040 Add command test for `AdvanceCutover`.

## Phase 5: Live Legacy Connector

- [ ] T041 Add `config/inventory.php` keys: `legacy_mysql_dsn`,
       `legacy_mysql_username`, `legacy_mysql_password`,
       `legacy_mysql_read_timeout`, `legacy_parity_interval_minutes`.
- [ ] T042 Update `.env.example` with `LEGACY_MYSQL_DSN`,
       `LEGACY_MYSQL_USERNAME`, `LEGACY_MYSQL_PASSWORD`.
- [ ] T043 Add `App\Services\Inventory\LegacyConnectorService`:
       (a) Open a read-only MySQL connection.
       (b) Read `stock_availability` rows modified since the last connector run.
       (c) Pipe rows through `LegacyParityVerifier` (M001 service; no changes
           to that service).
       (d) Record a `legacy_connector_runs` row and a `inventory_drift_reports`
           row.
       (e) Handle `connector_unavailable`: log and return without exception.
- [ ] T044 Add `App\Console\Commands\Inventory\RunLegacyConnector` artisan
       command. Register in the scheduler at the interval from config.
- [ ] T045 Add feature tests for `LegacyConnectorService` using a SQLite in-
       memory stub of the legacy schema (validates row parsing without MySQL).
- [ ] T046 Add feature test: connector unavailable returns `connector_unavailable`
       status on `legacy_connector_runs` and does not throw.
- [ ] T047 Add routes: `GET /api/inventory/legacy-connector/runs`,
       `POST /api/inventory/legacy-connector/run` (manual trigger, gated to
       `inventory.parity` scope).

## Phase 6: Advisory Locks and Outbox SKIP LOCKED

- [ ] T048 Add `App\Services\Inventory\AdvisoryLockService` with
       `lockBalance(tenantId, skuId, locationId)`. On Postgres: calls
       `DB::statement('SELECT inv_lock_balance(?, ?, ?)')`. On SQLite: no-op.
- [ ] T049 Update `LedgerWriter` (M001 service) to inject and call
       `AdvisoryLockService::lockBalance` at the start of the reservation,
       commit, and sale write transaction.
- [ ] T050 Update `OutboxDrainService` (M005 service) to use
       `FOR UPDATE SKIP LOCKED` on Postgres. Add driver guard; SQLite drain
       uses existing logic.
- [ ] T051 [PG] Add `@group postgres` test proving that two concurrent calls to
       `lockBalance` for the same (tenant, SKU, location) from separate
       transactions serialize: the second call blocks until the first transaction
       commits.
- [ ] T052 [PG] Add `@group postgres` test proving that concurrent outbox drain
       workers using `SKIP LOCKED` do not process the same outbox row twice.
- [ ] T053 Add unit test for `AdvisoryLockService` driver guard: on SQLite,
       `lockBalance` returns without executing any SQL.

## Phase 7: Observability

- [ ] T054 Add `App\Http\Controllers\Api\Inventory\HealthController` with
       `live()` and `ready()` actions. `live()` returns `{"status":"ok"}`. 
       `ready()` checks DB connection and legacy connector config; returns 200
       or 503.
- [ ] T055 Add routes: `GET /api/inventory/health/live`,
       `GET /api/inventory/health/ready`. No auth middleware.
- [ ] T056 Add `App\Http\Controllers\Api\Inventory\MetricsController` with
       `index()` action exposing outbox pending count, reaper lag, last drift
       count, last parity run age, and projection throughput (ledger entries
       per minute for the last five minutes).
- [ ] T057 Add route: `GET /api/inventory/metrics` (requires `inventory.read`
       scope).
- [ ] T058 Add feature tests for `HealthController`: live always 200; ready 200
       on healthy DB; ready 503 when DB::connection throws.
- [ ] T059 Add feature tests for `MetricsController`: response includes all
       required metric keys; counts are non-negative integers or floats.

## Phase 8: RLS Integration Tests

- [ ] T060 [PG] Add `tests/Feature/Inventory/RlsTest.php` with `@group postgres`.
       Tests:
       (a) SELECT on `inventory_balances` without `SET LOCAL app.tenant_id`
           returns empty result.
       (b) SELECT after `SET LOCAL app.tenant_id = 'tenant-a'` returns only
           tenant-a rows.
       (c) A request missing `X-Tenant-Code` is rejected by middleware before
           any query.
       (d) A cross-tenant balance read attempt via direct SQL is blocked by RLS.
- [ ] T061 [PG] Add `tests/Feature/Inventory/AdvisoryLockTest.php` with
       `@group postgres`. Tests:
       (a) Concurrent reservation writes for the same hot row serialize
           (one succeeds, one blocks then succeeds with correct final balance).
       (b) Concurrent writes for different (SKU, location) pairs run in parallel
           (no unnecessary serialization).
       (c) Deadlock is detected and resolved within 5 seconds when locks are
           acquired in opposite order by two transactions.

## Phase 9: Hardening and Exit

- [ ] T062 Confirm `.env.example` is updated with all new M007 environment
       variables.
- [ ] T063 [P] Run SQLite suite: `php artisan test --exclude-group postgres`.
       All existing tests must pass without modification.
- [ ] T064 [P] Run Postgres lane: `php artisan test --group postgres` (or full
       suite on Postgres connection).
- [ ] T065 Run `vendor/bin/pint` and commit formatting changes.
- [ ] T066 [P] Run `npm run build` if any frontend or Vite config changed.
- [ ] T067 Review route list and confirm only intended M007 routes were added.
- [ ] T068 Review all new migrations for correct driver guards on Postgres-only
       features.
- [ ] T069 Write the production cutover runbook (step-by-step instructions for
       advancing a tenant through shadow → dual_write → primary in production,
       with rollback steps for each stage).
- [ ] T070 Review all M001 open question answers in `research.md` and flag any
       that are marked **NEEDS HUMAN DECISION** for stakeholder sign-off.
- [ ] T071 Confirm `cutover_events` has rows for every gate check and phase
       change performed in the staging smoke flow.
- [ ] T072 Update this task list with completed status before declaring M007
       complete.

## Suggested Implementation Order

1. Complete Phase 0 and Phase 1 first; do not enable RLS until the index review
   migration is applied (a table scan at RLS policy evaluation time can be
   catastrophic on large tables without indexes).
2. Complete Phase 2 (models) and Phase 3 (auth) next; auth gates every other
   endpoint.
3. Complete Phase 4 (cutover) before Phase 5 (connector); the connector feeds
   the gate clock.
4. Complete Phase 5 (connector) before Phase 6 (advisory locks) so the full
   parity pipeline can be tested end-to-end.
5. Complete Phase 7 (observability) in parallel with Phase 6.
6. Complete Phase 8 (RLS integration) on the Postgres CI lane after Phase 1B is
   merged.
7. Phase 9 is the exit gate; all tasks in all earlier phases must be complete.
