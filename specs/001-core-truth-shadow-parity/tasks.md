# Tasks: Core Truth + Shadow Parity

Status: Draft
Spec: `spec.md`
Plan: `plan.md`

## Conventions

- `[P]` means the task can be done in parallel with other tasks in the same phase.
- Each implementation task should include or update tests unless explicitly marked as documentation.
- Do not modify unrelated deleted Rust files.

## Phase 0: Planning Artifacts

- [ ] T001 Confirm `plan.md` remains the planning index and this milestone packet is the source of truth.
- [ ] T002 Review `spec.md`, `plan.md`, `data-model.md`, and `contracts/api.md` for consistency before implementation.
- [ ] T003 Decide the default local tenant code and document it in implementation notes if different from `tes`.

## Phase 1: Laravel API Foundation

- [ ] T004 Create `config/inventory.php` with `api_key`, default tenant code, pagination defaults, and feature flags.
- [ ] T005 Update `.env.example` with `INVENTORY_API_KEY` and default inventory tenant config.
- [ ] T006 Create `routes/api.php` and register it from `bootstrap/app.php`.
- [ ] T007 Add `app/Http/Middleware/InventoryApiKey.php`.
- [ ] T008 Add tenant resolution middleware or request helper for `X-Tenant-Code`.
- [ ] T009 Add consistent JSON error handling for inventory domain exceptions.
- [ ] T010 [P] Add inventory route group under `/api/inventory`.
- [ ] T011 [P] Add base feature test proving missing API key returns `401`.
- [ ] T012 [P] Add base feature test proving unknown tenant returns `404`.

## Phase 2: Schema

- [ ] T013 Create migration for `tenants`.
- [ ] T014 Create migration for `inventory_actors`.
- [ ] T015 Create migration for `skus`.
- [ ] T016 Create migration for `locations`.
- [ ] T017 Create migration for `stock_ledger_entries`.
- [ ] T018 Create migration for `inventory_balances`.
- [ ] T019 Create migration for `legacy_stock_snapshots`.
- [ ] T020 Create migration for `legacy_stock_snapshot_lines`.
- [ ] T021 Create migration for `inventory_drift_reports`.
- [ ] T022 Create migration for `inventory_drift_lines`.
- [ ] T023 Add migration constraints and indexes from `data-model.md`.
- [ ] T024 Run migrations with SQLite test configuration.

## Phase 3: Models, Enums, Factories, Seeders

- [ ] T025 Add `App\Models\Inventory\Tenant`.
- [ ] T026 Add `App\Models\Inventory\InventoryActor`.
- [ ] T027 Add `App\Models\Inventory\Sku`.
- [ ] T028 Add `App\Models\Inventory\Location`.
- [ ] T029 Add `App\Models\Inventory\StockLedgerEntry`.
- [ ] T030 Add `App\Models\Inventory\InventoryBalance`.
- [ ] T031 Add `App\Models\Inventory\LegacyStockSnapshot`.
- [ ] T032 Add `App\Models\Inventory\LegacyStockSnapshotLine`.
- [ ] T033 Add `App\Models\Inventory\InventoryDriftReport`.
- [ ] T034 Add `App\Models\Inventory\InventoryDriftLine`.
- [ ] T035 [P] Add inventory enums for movement type, tracking type, location type, actor type, snapshot status, and drift classification.
- [ ] T036 [P] Add factories for tenant, actor, SKU, location, ledger entry, balance, snapshot, and drift report models.
- [ ] T037 [P] Add `Database\Seeders\InventorySeeder` with a local tenant, system actor, sample SKUs, and sample locations.
- [ ] T038 Add relationship tests for core models.

## Phase 4: Domain Services

- [ ] T039 Add `SellableQuantity` service and unit tests.
- [ ] T040 Add `InventoryPayloadHasher` and unit tests.
- [ ] T041 Add inventory domain exception classes with stable error codes.
- [ ] T042 Add `BalanceProjector` service for applying accepted ledger deltas.
- [ ] T043 Add `LedgerWriter` service for transactional writes.
- [ ] T044 Add idempotency replay behavior for identical payloads.
- [ ] T045 Add idempotency conflict behavior for changed payloads.
- [ ] T046 Add negative on-hand rejection.
- [ ] T047 Add reason-code validation for adjustment out, damage, loss, and correction movements.
- [ ] T048 Add tests proving ledger writes update balances atomically.
- [ ] T049 Add tests proving ledger retry returns the same ledger entry.
- [ ] T050 Add tests proving conflicting idempotency keys fail.
- [ ] T051 Add tests proving direct correction creates a new ledger entry.

## Phase 5: Opening Balance and Movement APIs

- [ ] T052 Add request validation for opening balances.
- [ ] T053 Add `OpeningBalanceController`.
- [ ] T054 Add route `POST /api/inventory/opening-balances`.
- [ ] T055 Add feature tests for opening balance creation.
- [ ] T056 Add feature tests for duplicate opening balance idempotency.
- [ ] T057 Add request validation for receipts.
- [ ] T058 Add `ReceiptController`.
- [ ] T059 Add route `POST /api/inventory/receipts`.
- [ ] T060 Add feature tests for receipt creation.
- [ ] T061 Add request validation for adjustments.
- [ ] T062 Add `AdjustmentController`.
- [ ] T063 Add route `POST /api/inventory/adjustments`.
- [ ] T064 Add feature tests for adjustment in, adjustment out, missing reason code, and negative on-hand rejection.

## Phase 6: Read APIs

- [ ] T065 Add balance query service with tenant, SKU, location, active, and pagination filters.
- [ ] T066 Add `BalanceController`.
- [ ] T067 Add route `GET /api/inventory/balances`.
- [ ] T068 Add feature tests for balance filtering and sellable output.
- [ ] T069 Add ledger query service with tenant, SKU, location, movement type, source, actor, date, and pagination filters.
- [ ] T070 Add `LedgerController`.
- [ ] T071 Add route `GET /api/inventory/ledger`.
- [ ] T072 Add feature tests for ledger filtering and response fields.

## Phase 7: Legacy Snapshot and Parity

- [ ] T073 Add `LegacySnapshotImporter` service.
- [ ] T074 Add tests proving snapshot import does not mutate balances.
- [ ] T075 Add request validation for snapshot imports.
- [ ] T076 Add `LegacySnapshotController`.
- [ ] T077 Add route `POST /api/inventory/legacy-snapshots`.
- [ ] T078 Add `LegacyParityVerifier` service.
- [ ] T079 Add tests for matched, quantity drift, missing in inventory, missing in legacy, and unmapped reference classifications.
- [ ] T080 Add `LegacySnapshotVerificationController`.
- [ ] T081 Add route `POST /api/inventory/legacy-snapshots/{snapshot}/verify`.
- [ ] T082 Add `DriftReportController`.
- [ ] T083 Add route `GET /api/inventory/drift-reports/{report}`.
- [ ] T084 Add feature tests for creating and reading drift reports.

## Phase 8: Replay Verification

- [ ] T085 Add `ReplayVerifier` service.
- [ ] T086 Add tests proving replay matches stored balances.
- [ ] T087 Add tests proving replay detects direct balance corruption.
- [ ] T088 Add `InventoryReplayVerify` artisan command.
- [ ] T089 Add command tests for replay verification.
- [ ] T090 Add route `POST /api/inventory/replay/verify`.
- [ ] T091 Add feature tests for API-triggered replay.

## Phase 9: Hardening and Documentation

- [ ] T092 Ensure `tests/Pest.php` enables `RefreshDatabase` for inventory feature tests or uses a scoped test base trait.
- [ ] T093 Add API examples to `README.md` or a dedicated docs file after implementation.
- [ ] T094 Run `vendor/bin/pint` and commit formatting changes.
- [ ] T095 Run `php artisan test`.
- [ ] T096 Run `npm run build` if frontend or Vite config changed.
- [ ] T097 Run `composer validate` if Composer metadata changed.
- [ ] T098 Run `npm ls` if package metadata changed.
- [ ] T099 Review route list and confirm only intended inventory routes were added.
- [ ] T100 Review migrations for tenant indexes and uniqueness constraints.
- [ ] T101 Review tests for coverage of every acceptance criterion.
- [ ] T102 Update this task list with completed status before starting Milestone 002.

## Suggested Implementation Order

1. Finish Phases 1 through 4 first. These are the domain foundation.
2. Implement write APIs before read APIs so reads have real data paths.
3. Implement parity after core reads are stable.
4. Implement replay verification before final hardening.
5. Do not begin reservations or storefront sync until M1 exit criteria are met.
