# Tasks: Storefront Sync Outbox

Status: Draft
Spec: `spec.md`
Plan: `plan.md`

## Conventions

- `[P]` means the task can be done in parallel with other tasks in the same phase.
- Each implementation task should include or update tests unless explicitly marked as documentation.
- Do not use `FOR UPDATE SKIP LOCKED` in any migration, query, or test file.
- All timestamps must be UTC.

## Phase 0: Entry Gate

- [ ] T001 Confirm M004 is complete: `compute_display_quantity` is implemented, storefronts and channel_inventory_policies migrations pass, all M004 tests pass.
- [ ] T002 Confirm M001 `LedgerWriter` is the sole accepted ledger write path and tests prove no direct balance mutation.
- [ ] T003 Review `spec.md`, `plan.md`, `data-model.md`, and `contracts/api.md` for M005 consistency before implementation.

## Phase 1: Schema and Migrations

- [ ] T004 Create migration for `inventory_outbox` with columns: `id`, `tenant_id`, `storefront_id`, `sku_id`, `delta`, `absolute_qty`, `request_id`, `available_after`, `attempts`, `locked_by`, `locked_until`, `status`, `last_error`, `correlation_id`, `ledger_entry_id`, `created_at`, `updated_at`. Add `chk_outbox_payload` constraint enforcing exactly one of `delta`/`absolute_qty` is non-null.
- [ ] T005 Create migration for `outbox_responses` with columns: `id`, `outbox_id`, `received_at`, `channel_doc_id`, `http_status`, `body`, `created_at`.
- [ ] T006 Create migration for `reconciliation_runs` with columns: `id`, `tenant_id`, `storefront_id`, `status`, `total_checked`, `diverged_count`, `repairs_emitted`, `started_at`, `finished_at`, `metadata`, `created_at`, `updated_at`.
- [ ] T007 Create migration for `reconciliation_lines` with columns: `id`, `reconciliation_run_id`, `tenant_id`, `storefront_id`, `sku_id`, `sku_code`, `our_qty`, `channel_qty`, `diverged`, `repair_outbox_id`, `created_at`.
- [ ] T008 Add indexes from `data-model.md`: `ix_outbox_claim` on `(storefront_id, available_after)` WHERE `status = 'pending'` (document that this partial index is Postgres-only; SQLite will use a plain index on the same columns), `ix_outbox_ledger` on `(ledger_entry_id)`.
- [ ] T009 Run all migrations with SQLite test configuration and confirm `php artisan migrate:fresh` passes.
- [ ] T010 [P] Add `OutboxStatus` enum: `pending`, `in_flight`, `sent`, `failed`, `dead`, `superseded`.
- [ ] T011 [P] Add `ChannelKind` enum: `shopify`, `daraz`, `woocommerce`, `manual`, `pos`.

## Phase 2: Models and Factories

- [ ] T012 Add `App\Models\Inventory\InventoryOutbox` Eloquent model with relationships to `Storefront`, `Sku`, `StockLedgerEntry`, and `OutboxResponse`.
- [ ] T013 Add `App\Models\Inventory\OutboxResponse` Eloquent model with relationship to `InventoryOutbox`.
- [ ] T014 Add `App\Models\Inventory\ReconciliationRun` Eloquent model with relationships to `Storefront`, `ReconciliationLine`.
- [ ] T015 Add `App\Models\Inventory\ReconciliationLine` Eloquent model with relationships to `ReconciliationRun`, `Sku`, `InventoryOutbox`.
- [ ] T016 [P] Add `InventoryOutboxFactory` with default `status = pending`, random `request_id`, and `available_after = now()`.
- [ ] T017 [P] Add `OutboxResponseFactory`.
- [ ] T018 [P] Add `ReconciliationRunFactory`.
- [ ] T019 Add relationship tests for outbox, response, reconciliation models.

## Phase 3: Outbox Emit

- [ ] T020 Add `App\Services\Inventory\OutboxEmitter` with method `emit(StockLedgerEntry $entry): void`.
- [ ] T021 In `OutboxEmitter::emit`: load storefronts for the entry's tenant that have `manage_stocks = true`.
- [ ] T022 In `OutboxEmitter::emit`: for each storefront, call `compute_display_quantity`; skip if result is `Hidden` or `qty` is null.
- [ ] T023 In `OutboxEmitter::emit`: determine `delta` vs `absolute_qty` based on movement type (physical movements with known on_hand delta → `delta`; reconciliation repairs → `absolute_qty`).
- [ ] T024 In `OutboxEmitter::emit`: skip emit if `movement_type.affects_storefront_qty()` is false.
- [ ] T025 Integrate `OutboxEmitter::emit` into `LedgerWriter`'s transaction — call after the ledger row is inserted and the balance is updated, but inside the same `DB::transaction`.
- [ ] T026 Add unit test: ledger write with qualifying movement type creates one outbox row per qualifying storefront.
- [ ] T027 Add unit test: `Rack`, `Unrack`, `QcPass`, `QcFail`, `MarkUndamaged`, `MarkFound` movement types produce no outbox rows.
- [ ] T028 Add unit test: storefront with `manage_stocks = false` produces no outbox row.
- [ ] T029 Add unit test: storefront whose policy resolves to Hidden for the SKU produces no outbox row.
- [ ] T030 Add unit test: `Reserve` and `Commit` movement types produce outbox rows (available changed).
- [ ] T031 Add unit test: duplicate ledger write via idempotency replay produces no additional outbox rows.
- [ ] T032 Add unit test: SKU displayed on two storefronts produces two outbox rows from one ledger write.
- [ ] T033 Add unit test: `OutboxEmitter` is called inside the ledger write transaction — a rolled-back transaction leaves no outbox rows.

## Phase 4: Channel Adapters

- [ ] T034 Add `App\Adapters\Inventory\ChannelAdapterInterface` with methods `kind()`, `adjustInventory(array $adjustments): array`, `setInventory(array $sets): array`, `pullProductInventory(string $skuCode): ?int`.
- [ ] T035 Add value objects `InventoryAdjustment` (sku_code, delta, request_id) and `InventorySet` (sku_code, absolute_qty, request_id).
- [ ] T036 Add `AdjustmentResult` and `SetResult` value objects (request_id, channel_doc_id, success, error).
- [ ] T037 Add `ChannelAdapterException` with sub-types: `TransportException`, `AuthException`, `RateLimitedException` (with `retry_after_secs`), `BadRequestException`, `UpstreamException`, `NotConfiguredException`.
- [ ] T038 [P] Add `ShopifyAdapter` skeleton implementing `ChannelAdapterInterface`. All methods throw `NotConfiguredException`.
- [ ] T039 [P] Add `DarazAdapter` skeleton implementing `ChannelAdapterInterface`. All methods throw `NotConfiguredException`.
- [ ] T040 [P] Add `WooCommerceAdapter` skeleton implementing `ChannelAdapterInterface`. All methods throw `NotConfiguredException`.
- [ ] T041 [P] Add `ManualAdapter` skeleton implementing `ChannelAdapterInterface`. All methods throw `NotConfiguredException`.
- [ ] T042 [P] Add `PosAdapter` skeleton implementing `ChannelAdapterInterface`. All methods throw `NotConfiguredException`.
- [ ] T043 Add `FakeChannelAdapter` with configurable success/failure responses and call recording.
- [ ] T044 Add `ChannelAdapterRegistry` service that resolves the correct adapter for a given `ChannelKind`.
- [ ] T045 Add unit tests for `ChannelAdapterRegistry` resolution.
- [ ] T046 Add unit test: `FakeChannelAdapter` records adjustInventory and setInventory calls.

## Phase 5: Drain Worker

- [ ] T047 Add `App\Services\Inventory\OutboxClaimer` with method `claimBatch(int $size, Carbon $now): Collection`. Uses portable `locked_until IS NULL OR locked_until < ?` predicate. Documents `FOR UPDATE SKIP LOCKED` as M007 upgrade.
- [ ] T048 Add `App\Services\Inventory\OutboxDispatcher` with method `dispatch(InventoryOutbox $row): void`.
- [ ] T049 In `OutboxDispatcher::dispatch`: resolve adapter via `ChannelAdapterRegistry` using the storefront's `channel_kind`.
- [ ] T050 In `OutboxDispatcher::dispatch`: if row has `absolute_qty`, mark all older pending `delta` rows for the same `(storefront_id, sku_id)` as `superseded` before dispatching.
- [ ] T051 In `OutboxDispatcher::dispatch`: call `setInventory` for `absolute_qty` rows and `adjustInventory` for `delta` rows.
- [ ] T052 In `OutboxDispatcher::dispatch`: write `OutboxResponse` row after every attempt.
- [ ] T053 In `OutboxDispatcher::dispatch`: on success, set `status = sent`.
- [ ] T054 In `OutboxDispatcher::dispatch`: on `RateLimitedException` or `UpstreamException`, increment `attempts`, compute exponential backoff for `available_after`, set `status = failed`, clear lease.
- [ ] T055 In `OutboxDispatcher::dispatch`: on `attempts >= max_attempts`, set `status = dead`.
- [ ] T056 In `OutboxDispatcher::dispatch`: on `NotConfiguredException`, set `status = dead` immediately (configuration failure, not retryable).
- [ ] T057 Add `App\Console\Commands\Inventory\OutboxDrain` artisan command. Runs claim/dispatch loop. Processes rows per `(storefront_id, sku_id)` in `created_at` ASC order.
- [ ] T058 Register `OutboxDrain` in the Laravel scheduler at a sensible default interval. Document the interval in `config/inventory.php`.
- [ ] T059 Add unit test: `OutboxClaimer` does not claim rows where `available_after` is in the future.
- [ ] T060 Add unit test: `OutboxClaimer` reclaims a row after its lease expires.
- [ ] T061 Add unit test: `OutboxDispatcher` writes `OutboxResponse` on success.
- [ ] T062 Add unit test: `OutboxDispatcher` writes `OutboxResponse` on failure.
- [ ] T063 Add unit test: `OutboxDispatcher` applies backoff on `RateLimitedException`.
- [ ] T064 Add unit test: `OutboxDispatcher` dead-letters after max attempts.
- [ ] T065 Add unit test: `absolute_qty` row supersedes older pending `delta` rows for the same `(storefront_id, sku_id)`.
- [ ] T066 Add unit test: processing order is `created_at` ASC per `(storefront_id, sku_id)`.
- [ ] T067 Add unit test: `NotConfiguredException` causes immediate dead-letter.
- [ ] T068 Add feature test: `OutboxDrain` command runs on SQLite with seeded outbox rows, using `FakeChannelAdapter`.

## Phase 6: Reconciliation

- [ ] T069 Add `App\Services\Inventory\ReconciliationService` with method `reconcileStorefront(Storefront $storefront, Carbon $now): ReconciliationRun`.
- [ ] T070 In `ReconciliationService`: for each SKU visible on the storefront, call `pullProductInventory` and `compute_display_quantity`.
- [ ] T071 In `ReconciliationService`: record a `ReconciliationLine` for each SKU with `our_qty`, `channel_qty`, and `diverged` flag.
- [ ] T072 In `ReconciliationService`: for each diverged line, emit an `absolute_qty` outbox row with a fresh `request_id`.
- [ ] T073 In `ReconciliationService`: skip storefronts with `manage_stocks = false`.
- [ ] T074 Add `App\Console\Commands\Inventory\OutboxReconcile` artisan command accepting `--storefront=<code>` and `--tenant=<code>`.
- [ ] T075 Register `OutboxReconcile` in the Laravel scheduler at a configurable interval.
- [ ] T076 Add unit test: `ReconciliationService` emits no outbox row when our qty matches channel qty.
- [ ] T077 Add unit test: `ReconciliationService` emits `absolute_qty` outbox row when quantities diverge.
- [ ] T078 Add unit test: `ReconciliationService` skips storefront with `manage_stocks = false`.
- [ ] T079 Add unit test: `ReconciliationService` records all lines in the run, including matching ones.
- [ ] T080 Add feature test: `OutboxReconcile` command stores a `ReconciliationRun` header with correct counts.

## Phase 7: Operational API

- [ ] T081 Add `App\Http\Requests\Inventory\OutboxIndexRequest` with filters: `storefront_code`, `sku_code`, `status`, `from`, `to`, `page`, `per_page`.
- [ ] T082 Add `App\Http\Controllers\Api\Inventory\OutboxController` with `index` and `show` actions.
- [ ] T083 Add route `GET /api/inventory/outbox`.
- [ ] T084 Add route `GET /api/inventory/outbox/{id}`.
- [ ] T085 Add `App\Http\Controllers\Api\Inventory\OutboxRetryController` with `store` action.
- [ ] T086 Add route `POST /api/inventory/outbox/{id}/retry`.
- [ ] T087 In `OutboxRetryController::store`: return `409` if the row status is not `dead`.
- [ ] T088 In `OutboxRetryController::store`: reset `status = pending`, `attempts = 0`, `available_after = now()`, `locked_by = null`, `locked_until = null`.
- [ ] T089 Add `App\Http\Controllers\Api\Inventory\StorefrontReconcileController` with `store` action.
- [ ] T090 Add route `POST /api/inventory/storefronts/{code}/reconcile`.
- [ ] T091 Add feature test: `GET /api/inventory/outbox` returns paginated rows filtered by status.
- [ ] T092 Add feature test: `GET /api/inventory/outbox/{id}` returns row with nested response history.
- [ ] T093 Add feature test: `POST /api/inventory/outbox/{id}/retry` resets a dead row to pending.
- [ ] T094 Add feature test: `POST /api/inventory/outbox/{id}/retry` returns `409` for non-dead row.
- [ ] T095 Add feature test: `POST /api/inventory/storefronts/{code}/reconcile` triggers a reconciliation run and returns the run id.

## Phase 8: Hardening and Documentation

- [ ] T096 Ensure all outbox feature tests use `RefreshDatabase`.
- [ ] T097 Add `config/inventory.php` keys: `outbox.max_attempts`, `outbox.base_backoff_seconds`, `outbox.claim_batch_size`, `outbox.drain_interval_seconds`, `reconciliation.interval_minutes`.
- [ ] T098 Update `.env.example` with outbox configuration env vars.
- [ ] T099 Add inline comment in `OutboxClaimer` directing to M007 for `FOR UPDATE SKIP LOCKED` production hardening.
- [ ] T100 Review all migrations for SQLite compatibility.
- [ ] T101 Review all new code for credential logging risks.
- [ ] T102 Run `vendor/bin/pint`.
- [ ] T103 Run `php artisan test`.
- [ ] T104 Run `npm run build` if any Vite/frontend files changed.
- [ ] T105 Review route list and confirm only intended M005 routes were added.
- [ ] T106 Review task list and confirm all exit criteria in `milestone.md` are met.
- [ ] T107 Update this task list with completed status before starting Milestone 006.

## Suggested Implementation Order

1. Complete Phases 0 and 1 first. Schema must be stable before services are built.
2. Implement Phase 3 (emit) before Phase 5 (drain); the drain worker needs seeded outbox rows.
3. Implement Phase 4 (adapters) before Phase 5 (drain); `OutboxDispatcher` depends on the adapter interface.
4. Implement Phase 6 (reconciliation) after Phase 5 so the repair emit path can reuse `OutboxDispatcher`.
5. Implement Phase 7 (API) after Phase 5 and 6 so tests have real data.
6. Do not begin M006 until M005 exit criteria are met.
