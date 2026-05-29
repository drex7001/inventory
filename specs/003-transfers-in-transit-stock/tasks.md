# Tasks: Transfers + In-Transit Stock

Status: Draft
Spec: `spec.md`
Plan: `plan.md`

## Conventions

- `[P]` means the task can be done in parallel with other tasks in the same phase.
- Each implementation task should include or update tests unless explicitly marked as documentation.
- Do not modify M001 or M002 spec files.
- Do not touch deleted Rust files.

## Phase 0: Planning Review

- [ ] T001 Confirm `spec.md`, `data-model.md`, `contracts/api.md`, and `tasks.md` are consistent before writing implementation code.
- [ ] T002 Confirm `inventory_balances` migration from M002 already includes `in_transfer` and `incoming` columns; if not, plan an additive migration in Phase 2.
- [ ] T003 Confirm the M001 `LedgerWriter` service accepts extension for new movement types without a breaking change.

## Phase 1: Enum and State Machine

- [ ] T004 Add `App\Enums\Inventory\TransferState` backed enum with values `pending`, `processing`, `in_transit`, `completed`, `cancelled`.
- [ ] T005 Add `App\Services\Inventory\TransferStateGuard` with `canTransitionTo(TransferState $from, TransferState $to): bool` and `assertCanTransition(TransferState $from, TransferState $to): void` that throws a domain exception on illegal transitions.
- [ ] T006 Add unit test `tests/Unit/Inventory/TransferStateMachineTest.php` covering all 25 cells of the transition matrix (5×5 including self-transitions).
- [ ] T007 Add unit test asserting `Completed` and `Cancelled` are terminal.
- [ ] T008 Add unit test asserting state skipping is rejected (Pending → InTransit, Pending → Completed).
- [ ] T009 Add unit test asserting all self-transitions are rejected.
- [ ] T010 Add unit test asserting cancel is legal from Pending, Processing, and InTransit only.

## Phase 2: Schema and Models

- [ ] T011 Create migration for `inventory_transfers` table per `data-model.md`.
- [ ] T012 Create migration for `inventory_transfer_items` table per `data-model.md`.
- [ ] T013 Add additive migration to add `in_transfer` (integer, default 0) to `inventory_balances` if not present from M002.
- [ ] T014 Add additive migration to add `incoming` (integer, default 0) to `inventory_balances` if not present from M002.
- [ ] T015 Extend the `movement_type` string enum (or application-level list) with `transfer_shipment` and `transfer_receipt`.
- [ ] T016 Run `php artisan migrate:fresh` against SQLite to confirm migrations are portable.
- [ ] T017 Add `App\Models\Inventory\InventoryTransfer` Eloquent model with casts for `state` as `TransferState`, and relationships to `from_location`, `to_location`, `actor`, `items`.
- [ ] T018 Add `App\Models\Inventory\InventoryTransferItem` Eloquent model with relationships to `transfer` and `sku`.
- [ ] T019 [P] Add `Database\Factories\Inventory\InventoryTransferFactory`.
- [ ] T020 [P] Add `Database\Factories\Inventory\InventoryTransferItemFactory`.
- [ ] T021 Add model relationship tests confirming `InventoryTransfer` has items and belongs to locations.

## Phase 3: Ledger Extension

- [ ] T022 Extend `App\Enums\Inventory\MovementType` (or equivalent) with `transfer_shipment` and `transfer_receipt`.
- [ ] T023 Extend `BalanceProjector` to handle `transfer_shipment`: `on_hand -= qty`, `in_transfer += qty` at origin.
- [ ] T024 Extend `BalanceProjector` to handle `transfer_receipt` at destination: `on_hand += qty`.
- [ ] T025 Extend `BalanceProjector` to handle `transfer_receipt` at origin (cancellation reversal): `on_hand += qty`, `in_transfer -= qty`.
- [ ] T026 Add `incoming` decrement to `BalanceProjector` when a `transfer_receipt` closes an inbound transfer at a destination.
- [ ] T027 Add unit tests for `BalanceProjector` covering the `transfer_shipment` and `transfer_receipt` projection paths.
- [ ] T028 Add unit tests proving replay can reconstruct `in_transfer` and `incoming` from ledger entries.

## Phase 4: Transfer Services

- [ ] T029 Add `App\Services\Inventory\TransferService` skeleton with `create`, `addItems`, `ship`, `receive`, and `cancel` methods.
- [ ] T030 Implement `TransferService::create`: validate locations, actor, idempotency; create transfer in Pending state; return created transfer.
- [ ] T031 Implement `TransferService::addItems`: assert transfer is in Pending or Processing; add item rows; transition Pending → Processing if needed; return updated transfer.
- [ ] T032 Implement `App\Services\Inventory\TransferShipmentWriter`: acquire row lock on origin balances; check on_hand sufficiency per line; write `transfer_shipment` ledger entries; update `in_transfer` at origin; update `incoming` at destination; store `shipment_entry_id` on transfer.
- [ ] T033 Implement `TransferService::ship`: call `TransferStateGuard::assertCanTransition(Processing, InTransit)`; delegate to `TransferShipmentWriter`; wrap in transaction.
- [ ] T034 Implement `App\Services\Inventory\TransferReceiptWriter`: write `transfer_receipt` ledger entries at destination; write `AdjustOut` entries for discrepant lines; update `incoming` at destination; update `in_transfer` at origin; store `receipt_entry_id` on transfer.
- [ ] T035 Implement `TransferService::receive`: call `TransferStateGuard::assertCanTransition(InTransit, Completed)`; validate received quantities; delegate to `TransferReceiptWriter`; wrap in transaction.
- [ ] T036 Implement `App\Services\Inventory\TransferCancellationWriter`: if transfer is InTransit, write compensating `transfer_receipt` at origin under original `correlation_id`; update `in_transfer` and `incoming`; else no ledger effect.
- [ ] T037 Implement `TransferService::cancel`: call `TransferStateGuard::assertCanTransition($current, Cancelled)`; delegate to `TransferCancellationWriter`; wrap in transaction.
- [ ] T038 Add service tests proving ship writes correct ledger entries and updates origin balance.
- [ ] T039 Add service tests proving ship is rejected when on_hand is insufficient.
- [ ] T040 Add service tests proving receive writes correct ledger entries and updates destination balance.
- [ ] T041 Add service tests proving receive discrepancy writes `AdjustOut` with `TRANSFER_DISCREPANCY`.
- [ ] T042 Add service tests proving over-receipt is rejected.
- [ ] T043 Add service tests proving cancel from InTransit writes compensating receipt at origin.
- [ ] T044 Add service tests proving cancel from Pending and Processing writes no ledger entries.
- [ ] T045 Add service tests proving idempotent retry on ship returns the original result without duplicate ledger entries.
- [ ] T046 Add service tests proving idempotent retry on receive returns the original result.
- [ ] T047 Add service tests proving idempotent retry on cancel returns the original result.
- [ ] T048 Add service tests proving idempotency conflict on ship with changed payload is rejected.

## Phase 5: API

- [ ] T049 Add `App\Http\Requests\Inventory\CreateTransferRequest` with validation rules.
- [ ] T050 Add `App\Http\Requests\Inventory\AddTransferItemsRequest` with validation rules.
- [ ] T051 Add `App\Http\Requests\Inventory\ShipTransferRequest` with validation rules.
- [ ] T052 Add `App\Http\Requests\Inventory\ReceiveTransferRequest` with validation rules.
- [ ] T053 Add `App\Http\Requests\Inventory\CancelTransferRequest` with validation rules.
- [ ] T054 Add `App\Http\Controllers\Api\Inventory\TransferController` with `store`, `addItems`, `ship`, `receive`, `cancel`, `show` methods.
- [ ] T055 Register transfer routes in `routes/api.php` under the existing `/api/inventory` group.
- [ ] T056 Add feature test `TransferCreateTest`: create succeeds, duplicate idempotency replay, idempotency conflict, same-location rejection, cross-tenant location rejection, missing actor rejection.
- [ ] T057 Add feature test `TransferAddItemsTest`: add to Pending (becomes Processing), add to Processing, reject add to InTransit, reject add to Completed, reject add to Cancelled, unknown SKU rejection, zero quantity rejection.
- [ ] T058 Add feature test `TransferShipTest`: ship from Processing succeeds, ship from wrong state returns 409, ship with insufficient on_hand returns 422, retry idempotency returns 200.
- [ ] T059 Add feature test `TransferReceiveTest`: full receive succeeds, partial receive writes discrepancy, over-receipt returns 422, receive from wrong state returns 409, retry returns 200.
- [ ] T060 Add feature test `TransferCancelTest`: cancel Pending, cancel Processing, cancel InTransit (reversal entry exists), cancel Completed returns 409, double-cancel returns 409, retry cancel returns 200.
- [ ] T061 Add feature test `TransferReadTest`: show existing transfer returns full response, show cross-tenant returns 404, show non-existent returns 404.
- [ ] T062 Confirm domain exception `inventory.transfer_invalid_transition` maps to HTTP 409.
- [ ] T063 Confirm domain exception `inventory.insufficient_on_hand_at_origin` maps to HTTP 422.
- [ ] T064 Confirm domain exception `inventory.over_receipt` maps to HTTP 422.

## Phase 6: Hardening

- [ ] T065 Run `vendor/bin/pint` and fix formatting.
- [ ] T066 Run `php artisan test` and confirm all tests pass.
- [ ] T067 Run `npm run build` if any Vite or frontend file was changed.
- [ ] T068 Run `composer validate` if Composer metadata changed.
- [ ] T069 Review route list and confirm only intended transfer routes were added.
- [ ] T070 Review migrations: confirm `in_transfer` and `incoming` cannot go negative; confirm `from_location_id <> to_location_id` constraint exists.
- [ ] T071 Review test coverage against every acceptance criterion in `spec.md`.
- [ ] T072 Review test coverage against every edge case in `spec.md`.
- [ ] T073 Update this task list with completed status before starting Milestone 004.

## Suggested Implementation Order

1. Complete Phase 1 (state machine) first; it has no database dependency and validates the domain contract.
2. Complete Phase 2 (schema) before Phase 3 (ledger extension) so models are available for service tests.
3. Complete Phase 3 (ledger extension) before Phase 4 (services) so the projector handles the new types.
4. Complete Phase 4 (services) before Phase 5 (API) so feature tests have a real service under the controller.
5. Do not begin Milestone 004 (Channel Policies) until the exit review is passed.
