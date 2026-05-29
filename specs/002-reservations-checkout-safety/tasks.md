# Tasks: Reservations + Checkout Safety

Status: Draft
Spec: `spec.md`
Plan: `plan.md`

## Conventions

- `[P]` means the task can be done in parallel with other tasks in the same phase.
- Each implementation task should include or update tests unless explicitly marked as documentation or scaffolding.
- Do not modify M001 migration files or M001 test files.
- Do not modify Rust files; they are deleted from the working tree.

## Phase 0: M001 Foundation Extension

- [ ] T001 Add movement type cases `Reserve`, `ReleaseReservation`, `Commit`, `ReleaseCommitment`, `PosSale`, `SaleShipment` to `app/Enums/Inventory/MovementType.php`.
- [ ] T002 Add projection rules for all six new movement types to `app/Services/Inventory/BalanceProjector.php` following the semantics in `plan.md`.
- [ ] T003 Run the full existing M001 test suite (`php artisan test`) and confirm zero regressions before writing any new code.
- [ ] T004 Add unit tests for each new projection rule confirming correct field changes and negative-balance rejection.

## Phase 1: Reservations Schema and Model

- [ ] T005 Create migration for `reservations` table (see `data-model.md` for columns, indexes, and SQLite guard for partial index).
- [ ] T006 Add `ReservationState` enum: `pending`, `committed`, `released`, `expired`.
- [ ] T007 Add `ReservationSourceKind` enum: `cart`, `pos`, `order_hold`, `transfer_hold`.
- [ ] T008 Add `App\Models\Inventory\Reservation` Eloquent model with `tenant`, `sku`, `location`, and `actor` relationships.
- [ ] T009 Add `Database\Factories\Inventory\ReservationFactory` covering all states and source kinds.
- [ ] T010 Run migrations with SQLite test configuration and confirm they pass.

## Phase 2: Reservation Service

- [ ] T011 Add `App\Services\Inventory\ReservationService` skeleton with `create`, `commit`, and `release` methods.
- [ ] T012 Implement `create`: resolve tenant/SKU/location/actor, check idempotency (replay or conflict), acquire `lockForUpdate` on balance row, check `available >= qty`, write `Reserve` ledger entry, create reservation record.
- [ ] T013 Implement `is_expired` predicate: returns true when `state = pending AND expires_at IS NOT NULL AND expires_at <= now()`.
- [ ] T014 Implement `commit`: acquire `lockForUpdate` on reservation row, check `is_expired` and state, write `Commit` ledger entry, update reservation state to `committed`.
- [ ] T015 Implement `release`: acquire `lockForUpdate` on reservation row, check state (pending → `ReleaseReservation`; committed → `ReleaseCommitment`; terminal → error), write ledger entry, update state to `released`.
- [ ] T016 [P] Add unit test for `is_expired` predicate: pending + past `expires_at` = expired; pending + future = not expired; pending + null = not expired; committed + past = not expired.
- [ ] T017 [P] Add feature test: create reservation, verify `reserved` increases and `available` decreases.
- [ ] T018 [P] Add feature test: reserve more than available returns `inventory.insufficient_available`.
- [ ] T019 [P] Add feature test: idempotent retry returns original reservation.
- [ ] T020 [P] Add feature test: conflicting idempotency key returns 409 with `inventory.idempotency_conflict`.
- [ ] T021 [P] Add feature test: commit happy path, verify `reserved` decreases and `committed` increases.
- [ ] T022 [P] Add feature test: commit expired reservation returns `inventory.reservation_expired`.
- [ ] T023 [P] Add feature test: commit already-committed reservation returns `inventory.reservation_not_pending`.
- [ ] T024 [P] Add feature test: release pending reservation, verify `reserved` decreases.
- [ ] T025 [P] Add feature test: release committed reservation, verify `committed` decreases.
- [ ] T026 [P] Add feature test: release already-released reservation returns `inventory.reservation_already_terminal`.
- [ ] T027 [P] Add feature test: release expired reservation returns `inventory.reservation_already_terminal`.

## Phase 3: Reaper Command

- [ ] T028 Add `App\Services\Inventory\ReservationReaper` with `reap(int $batchSize): int` method.
- [ ] T029 Implement reap: query pending + expired reservations in batches, `lockForUpdate` per row, re-check state, write `ReleaseReservation` ledger entry, set state to `expired`, return count.
- [ ] T030 Add `App\Console\Commands\InventoryReapReservations` artisan command that calls `ReservationReaper::reap` and outputs the count.
- [ ] T031 Register the command in the Laravel scheduler in `app/Console/Kernel.php` (or `routes/console.php` for Laravel 11+ style) — frequency left to operator configuration.
- [ ] T032 [P] Add feature test: reaper finds one expired pending reservation, reaped count = 1, ledger entry written, state = `expired`.
- [ ] T033 [P] Add feature test: reaper skips already-committed and already-released reservations.
- [ ] T034 [P] Add feature test: running reaper twice on the same set produces count = 0 on the second run.
- [ ] T035 [P] Add feature test: expired reservation rejected at commit after reaper has NOT run (expiry check is independent of state flag).

## Phase 4: POS Service

- [ ] T036 Add `App\Services\Inventory\PosService` skeleton with `scan`, `quickSale`, and `cartCommit` methods.
- [ ] T037 Implement `scan`: resolve barcode to SKU code, look up balance, return `on_hand`, `available`, `reserved`. No ledger write.
- [ ] T038 Implement `quickSale`: check idempotency, open transaction, `lockForUpdate` on balance row, check `available >= qty`, write `PosSale` ledger entry.
- [ ] T039 Implement `cartCommit`: open single transaction, iterate lines — for lines with `reservation_id` write `Commit` + `PosSale` in sequence; for lines without write quick-sale `PosSale`. All under one idempotency key.
- [ ] T040 [P] Add feature test: POS scan returns correct `on_hand`, `available`, `reserved` for known SKU.
- [ ] T041 [P] Add feature test: POS scan for unknown barcode returns 404.
- [ ] T042 [P] Add feature test: POS quick sale deducts `on_hand`, idempotent retry returns same result.
- [ ] T043 [P] Add feature test: POS quick sale with insufficient available returns `inventory.insufficient_available`.
- [ ] T044 [P] Add feature test: POS cart commit with reservation line commits and deducts `on_hand` atomically.
- [ ] T045 [P] Add feature test: POS cart commit with expired reservation returns `inventory.reservation_expired` and rolls back entire cart.
- [ ] T046 [P] Add feature test: POS cart commit with mixed reservation + quick-sale line, both resolved in one transaction.
- [ ] T047 Add concurrency feature test: two simultaneous `quickSale` requests for the last available unit — assert exactly one succeeds and one fails with `inventory.insufficient_available`.

## Phase 5: API Controllers and Routes

- [ ] T048 Add `CreateReservationRequest` form request with validation rules.
- [ ] T049 Add `CommitReservationRequest` form request.
- [ ] T050 Add `ReleaseReservationRequest` form request.
- [ ] T051 Add `ReservationController` with `store`, `index`, `commit`, `release` actions.
- [ ] T052 Add `PosScanRequest`, `PosQuickSaleRequest`, `PosCartCommitRequest` form requests.
- [ ] T053 Add `PosController` with `scan`, `quickSale`, `cartCommit` actions.
- [ ] T054 Append reservation and POS routes to the existing M001 route group in `routes/api.php`.
- [ ] T055 Confirm all M001 routes still resolve correctly after route additions.
- [ ] T056 Add feature test: missing API key returns 401 on all new routes.
- [ ] T057 Add feature test: unknown tenant returns 404 on all new routes.

## Phase 6: Balance Response Extension

- [ ] T058 Update the balance API response to include `available` as a computed field alongside the existing `reserved` and `committed` fields.
- [ ] T059 Add feature test: balance read after a reservation shows correct `available`, `reserved`, `committed`.

## Phase 7: Hardening and Verification

- [ ] T060 Add feature test confirming M001 `ReplayVerifier` passes after M002 movements (Reserve, Commit, PosSale) are in the ledger.
- [ ] T061 Review all new migrations for SQLite compatibility and partial-index guards.
- [ ] T062 Review all new service methods for missing `lockForUpdate` calls on balance row writes.
- [ ] T063 Review error codes returned by all new endpoints against the list in `spec.md` FR-026.
- [ ] T064 Run `vendor/bin/pint` and commit formatting.
- [ ] T065 Run `php artisan test` and confirm all M001 and M002 tests pass.
- [ ] T066 Run `npm run build` if any frontend or Vite config changed.
- [ ] T067 Run `composer validate` if Composer metadata changed.
- [ ] T068 Review route list and confirm only intended M002 routes were added.
- [ ] T069 Update this task list with completed status before starting Milestone 003.

## Suggested Implementation Order

1. Complete Phase 0 first: extend movement types and projector, confirm M001 tests pass.
2. Implement Phase 1 (schema/model) before Phase 2 (service).
3. Implement Phase 2 (ReservationService) before Phase 3 (Reaper) and Phase 4 (POS) — both depend on it.
4. Phase 3 and Phase 4 can proceed in parallel after Phase 2 is complete.
5. Complete Phase 5 (controllers/routes) after services are tested.
6. Phase 6 and Phase 7 are the final pass before M003 starts.
