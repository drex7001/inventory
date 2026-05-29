# Tasks: Core Truth + Shadow Parity

Status: Complete
Spec: `spec.md`
Plan: `plan.md`

## Conventions

- `[P]` means the task can be done in parallel with other tasks in the same phase.
- Each implementation task should include or update tests unless explicitly marked as documentation.
- Do not modify unrelated deleted Rust files.

## Phase 0: Planning Artifacts

- [X] T001 Confirm `plan.md` remains the planning index and this milestone packet is the source of truth.
- [X] T002 Review `spec.md`, `plan.md`, `data-model.md`, and `contracts/api.md` for consistency before implementation.
- [X] T003 Decide the default local tenant code and document it in implementation notes if different from `tes`.

## Phase 1: Laravel API Foundation

- [X] T004 Create `config/inventory.php` with `api_key`, default tenant code, pagination defaults, and feature flags.
- [X] T005 Update `.env.example` with `INVENTORY_API_KEY` and default inventory tenant config.
- [X] T006 Create `routes/api.php` and register it from `bootstrap/app.php`.
- [X] T007 Add `app/Http/Middleware/InventoryApiKey.php`.
- [X] T008 Add tenant resolution middleware or request helper for `X-Tenant-Code`.
- [X] T009 Add consistent JSON error handling for inventory domain exceptions.
- [X] T010 [P] Add inventory route group under `/api/inventory`.
- [X] T011 [P] Add base feature test proving missing API key returns `401`.
- [X] T012 [P] Add base feature test proving unknown tenant returns `404`.

## Phase 2: Schema

- [X] T013 Create migration for `tenants`.
- [X] T014 Create migration for `inventory_actors`.
- [X] T015 Create migration for `skus`.
- [X] T016 Create migration for `locations`.
- [X] T017 Create migration for `stock_ledger_entries`.
- [X] T018 Create migration for `inventory_balances`.
- [X] T019 Create migration for `legacy_stock_snapshots`.
- [X] T020 Create migration for `legacy_stock_snapshot_lines`.
- [X] T021 Create migration for `inventory_drift_reports`.
- [X] T022 Create migration for `inventory_drift_lines`.
- [X] T023 Add migration constraints and indexes from `data-model.md`.
- [X] T024 Run migrations with SQLite test configuration.

## Phase 3: Models, Enums, Factories, Seeders

- [X] T025 Add `App\Models\Inventory\Tenant`.
- [X] T026 Add `App\Models\Inventory\InventoryActor`.
- [X] T027 Add `App\Models\Inventory\Sku`.
- [X] T028 Add `App\Models\Inventory\Location`.
- [X] T029 Add `App\Models\Inventory\StockLedgerEntry`.
- [X] T030 Add `App\Models\Inventory\InventoryBalance`.
- [X] T031 Add `App\Models\Inventory\LegacyStockSnapshot`.
- [X] T032 Add `App\Models\Inventory\LegacyStockSnapshotLine`.
- [X] T033 Add `App\Models\Inventory\InventoryDriftReport`.
- [X] T034 Add `App\Models\Inventory\InventoryDriftLine`.
- [X] T035 [P] Add inventory enums for movement type, tracking type, location type, actor type, snapshot status, and drift classification.
- [X] T036 [P] Add factories for tenant, actor, SKU, location, ledger entry, balance, snapshot, and drift report models.
- [X] T037 [P] Add `Database\Seeders\InventorySeeder` with a local tenant, system actor, sample SKUs, and sample locations.
- [X] T038 Add relationship tests for core models.

## Phase 4: Domain Services

- [X] T039 Add `SellableQuantity` service and unit tests.
- [X] T040 Add `InventoryPayloadHasher` and unit tests.
- [X] T041 Add inventory domain exception classes with stable error codes.
- [X] T042 Add `BalanceProjector` service for applying accepted ledger deltas.
- [X] T043 Add `LedgerWriter` service for transactional writes.
- [X] T044 Add idempotency replay behavior for identical payloads.
- [X] T045 Add idempotency conflict behavior for changed payloads.
- [X] T046 Add negative on-hand rejection.
- [X] T047 Add reason-code validation for adjustment out, damage, loss, and correction movements.
- [X] T048 Add tests proving ledger writes update balances atomically.
- [X] T049 Add tests proving ledger retry returns the same ledger entry.
- [X] T050 Add tests proving conflicting idempotency keys fail.
- [X] T051 Add tests proving direct correction creates a new ledger entry.

## Phase 5: Opening Balance and Movement APIs

- [X] T052 Add request validation for opening balances.
- [X] T053 Add `OpeningBalanceController`.
- [X] T054 Add route `POST /api/inventory/opening-balances`.
- [X] T055 Add feature tests for opening balance creation.
- [X] T056 Add feature tests for duplicate opening balance idempotency.
- [X] T057 Add request validation for receipts.
- [X] T058 Add `ReceiptController`.
- [X] T059 Add route `POST /api/inventory/receipts`.
- [X] T060 Add feature tests for receipt creation.
- [X] T061 Add request validation for adjustments.
- [X] T062 Add `AdjustmentController`.
- [X] T063 Add route `POST /api/inventory/adjustments`.
- [X] T064 Add feature tests for adjustment in, adjustment out, missing reason code, and negative on-hand rejection.

## Phase 6: Read APIs

- [X] T065 Add balance query service with tenant, SKU, location, active, and pagination filters.
- [X] T066 Add `BalanceController`.
- [X] T067 Add route `GET /api/inventory/balances`.
- [X] T068 Add feature tests for balance filtering and sellable output.
- [X] T069 Add ledger query service with tenant, SKU, location, movement type, source, actor, date, and pagination filters.
- [X] T070 Add `LedgerController`.
- [X] T071 Add route `GET /api/inventory/ledger`.
- [X] T072 Add feature tests for ledger filtering and response fields.

## Phase 7: Legacy Snapshot and Parity

- [X] T073 Add `LegacySnapshotImporter` service.
- [X] T074 Add tests proving snapshot import does not mutate balances.
- [X] T075 Add request validation for snapshot imports.
- [X] T076 Add `LegacySnapshotController`.
- [X] T077 Add route `POST /api/inventory/legacy-snapshots`.
- [X] T078 Add `LegacyParityVerifier` service.
- [X] T079 Add tests for matched, quantity drift, missing in inventory, missing in legacy, and unmapped reference classifications.
- [X] T080 Add `LegacySnapshotVerificationController`.
- [X] T081 Add route `POST /api/inventory/legacy-snapshots/{snapshot}/verify`.
- [X] T082 Add `DriftReportController`.
- [X] T083 Add route `GET /api/inventory/drift-reports/{report}`.
- [X] T084 Add feature tests for creating and reading drift reports.

## Phase 8: Replay Verification

- [X] T085 Add `ReplayVerifier` service.
- [X] T086 Add tests proving replay matches stored balances.
- [X] T087 Add tests proving replay detects direct balance corruption.
- [X] T088 Add `InventoryReplayVerify` artisan command.
- [X] T089 Add command tests for replay verification.
- [X] T090 Add route `POST /api/inventory/replay/verify`.
- [X] T091 Add feature tests for API-triggered replay.

## Phase 9: Hardening and Documentation

- [X] T092 Ensure `tests/Pest.php` enables `RefreshDatabase` for inventory feature tests or uses a scoped test base trait.
- [X] T093 Add API examples to `README.md` or a dedicated docs file after implementation.
- [X] T094 Run `vendor/bin/pint` and commit formatting changes.
- [X] T095 Run `php artisan test`.
- [X] T096 Run `npm run build` if frontend or Vite config changed.
- [X] T097 Run `composer validate` if Composer metadata changed.
- [X] T098 Run `npm ls` if package metadata changed.
- [X] T099 Review route list and confirm only intended inventory routes were added.
- [X] T100 Review migrations for tenant indexes and uniqueness constraints.
- [X] T101 Review tests for coverage of every acceptance criterion.
- [X] T102 Update this task list with completed status before starting Milestone 002.

## Suggested Implementation Order

1. Finish Phases 1 through 4 first. These are the domain foundation.
2. Implement write APIs before read APIs so reads have real data paths.
3. Implement parity after core reads are stable.
4. Implement replay verification before final hardening.
5. Do not begin reservations or storefront sync until M1 exit criteria are met.
