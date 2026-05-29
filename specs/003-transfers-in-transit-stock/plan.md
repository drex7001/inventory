# Implementation Plan: Transfers + In-Transit Stock

Status: Draft
Spec: `spec.md`
Milestone: `milestone.md`

## Summary

Extend the Laravel inventory service with inter-location stock transfers. The implementation adds a transfer header model, a transfer items model, a typed state machine service, ledger writers for shipment and receipt, balance projections for `in_transfer` and `incoming`, and API endpoints to drive the full transfer lifecycle.

## Technical Context

- Runtime: PHP 8.3.
- Framework: Laravel 13.
- Test runner: Pest 4.
- Database posture: SQLite for tests; MySQL/Postgres in production. All new migrations must be SQLite-compatible.
- Ledger write path: reuse the M001 `LedgerWriter` and `BalanceProjector` services. Extend them to handle `transfer_shipment` and `transfer_receipt` movement types.
- Concurrency posture: reuse the M002 row-lock pattern when reading and checking origin balance before writing shipment entries.
- Auth posture: same `X-Inventory-Api-Key` and `X-Tenant-Code` headers as M001/M002.

## Constitution Gates

The implementation must satisfy these gates before work moves to the next milestone:

- The typed state machine is the sole authority on legal transitions; no controller or service bypasses it.
- Every state transition that has a ledger effect calls `LedgerWriter` inside a database transaction.
- `in_transfer` at origin equals the sum of accepted `transfer_shipment` entries minus accepted `transfer_receipt` entries for open inbound transfers at that location.
- `incoming` at destination equals the sum of open inbound transfers in InTransit state targeting that destination.
- No shipment is accepted if it would make `on_hand` negative at origin.
- Cancellation from InTransit writes a compensating `transfer_receipt` at origin.
- Discrepancies write a named `AdjustOut` with `TRANSFER_DISCREPANCY`; they do not silently round down.
- Idempotency is enforced for ship, receive, and cancel.
- All tests use `RefreshDatabase`.
- No serialized unit enforcement enters this milestone.

## Proposed Structure

```text
app/
  Enums/Inventory/
    TransferState.php
  Models/Inventory/
    InventoryTransfer.php
    InventoryTransferItem.php
  Services/Inventory/
    TransferService.php
    TransferStateGuard.php
    TransferShipmentWriter.php
    TransferReceiptWriter.php
    TransferCancellationWriter.php
  Http/Controllers/Api/Inventory/
    TransferController.php
  Http/Requests/Inventory/
    CreateTransferRequest.php
    AddTransferItemsRequest.php
    ShipTransferRequest.php
    ReceiveTransferRequest.php
    CancelTransferRequest.php
database/
  migrations/
    xxxx_create_inventory_transfers_table.php
    xxxx_create_inventory_transfer_items_table.php
  factories/Inventory/
    InventoryTransferFactory.php
    InventoryTransferItemFactory.php
tests/
  Feature/Inventory/
    TransferCreateTest.php
    TransferAddItemsTest.php
    TransferShipTest.php
    TransferReceiveTest.php
    TransferCancelTest.php
    TransferReadTest.php
  Unit/Inventory/
    TransferStateMachineTest.php
    TransferDiscrepancyTest.php
```

## Routing Plan

Add transfer routes to the existing `/api/inventory` route group in `routes/api.php`:

```text
POST   /api/inventory/transfers
POST   /api/inventory/transfers/{transfer}/items
POST   /api/inventory/transfers/{transfer}/ship
POST   /api/inventory/transfers/{transfer}/receive
POST   /api/inventory/transfers/{transfer}/cancel
GET    /api/inventory/transfers/{transfer}
```

All routes are protected by the existing `InventoryApiKey` middleware and tenant resolution middleware from M001.

## Database Plan

Two new tables:

- `inventory_transfers`: transfer header.
- `inventory_transfer_items`: line items.

Add `in_transfer` and `incoming` columns to `inventory_balances` if not already present after M002. These columns must default to 0 and must not be negative.

Extend the `movement_type` string enum to include `transfer_shipment` and `transfer_receipt`.

All constraints that reference database-specific features (partial indexes, CHECK constraints with subqueries) are guarded with database driver checks or written as portable alternatives. RLS is deferred.

## Service Design

### TransferStateGuard

Pure class, no database dependency. Implements the full transition matrix as a method that returns a typed result or throws a domain exception. Tested in isolation.

```php
// pseudo-signature
public function assertCanTransition(TransferState $from, TransferState $to): void;
```

### TransferService

Orchestrates the full lifecycle. Delegates to `TransferStateGuard`, `LedgerWriter`, and `BalanceProjector`. Wraps all state-changing operations in a database transaction.

### TransferShipmentWriter

Called by `TransferService::ship()`. Acquires a row lock on `inventory_balances` for the origin location (M002 pattern). Checks `on_hand >= qty` for each line. Writes `transfer_shipment` ledger entries. Updates `in_transfer` on origin. Updates `incoming` on destination. Stores `shipment_entry_id` on transfer.

### TransferReceiptWriter

Called by `TransferService::receive()`. Writes `transfer_receipt` ledger entries at destination. Writes `AdjustOut` entries for discrepant lines. Updates `in_transfer` on origin. Decrements `incoming` on destination. Stores `receipt_entry_id` on transfer.

### TransferCancellationWriter

Called by `TransferService::cancel()`. If transfer was InTransit, writes compensating `transfer_receipt` at origin with the original `correlation_id`. Updates `in_transfer` on origin. Decrements `incoming` on destination.

## Idempotency Strategy

Reuse the M001 `InventoryPayloadHasher` and idempotency key uniqueness constraint. Each of ship, receive, and cancel takes its own `idempotency_key` field in the request body. The key is scoped to the tenant and stored on the relevant ledger entry. Retries check hash match before re-executing the transition.

## Balance Projection Changes

Add to `BalanceProjector` (or extend the existing `apply_to_balance` rules):

- `transfer_shipment`: `on_hand -= qty`, `in_transfer += qty`.
- `transfer_receipt` at destination: `on_hand += qty`, `in_transfer -= qty` (where `in_transfer` tracks the mirror at origin — this field at destination is not incremented by shipment; `incoming` is the destination-side field).
- `transfer_receipt` at origin (cancellation reversal): `on_hand += qty`, `in_transfer -= qty`.
- `AdjustOut` with `TRANSFER_DISCREPANCY`: `on_hand -= qty` (same as any `AdjustOut`).

`incoming` is a soft projection updated by the service layer: incremented when a transfer enters InTransit, decremented when it closes (Completed or Cancelled).

## Concurrency

Ship operations acquire a row lock on `inventory_balances` for each origin location within the wrapping transaction, consistent with M002 reservation locks. This prevents two concurrent ship operations from both passing the on_hand check and then both writing, which would result in negative on_hand.

## Phases

### Phase 0: Planning Review

Review `spec.md`, `data-model.md`, and `contracts/api.md` for consistency before implementation begins.

### Phase 1: Enum and State Machine

Add `TransferState` enum. Implement `TransferStateGuard`. Write unit tests covering every cell of the transition matrix.

### Phase 2: Schema and Models

Add migrations for `inventory_transfers` and `inventory_transfer_items`. Add `in_transfer` and `incoming` to `inventory_balances`. Add Eloquent models and factories.

### Phase 3: Ledger Extension

Extend `LedgerWriter` / movement type enum to include `transfer_shipment` and `transfer_receipt`. Extend `BalanceProjector` to handle these types.

### Phase 4: Transfer Services

Implement `TransferShipmentWriter`, `TransferReceiptWriter`, `TransferCancellationWriter`, and `TransferService`. Add service-level tests for each flow including idempotency and edge cases.

### Phase 5: API

Add request classes, `TransferController`, and routes. Add feature tests for each endpoint.

### Phase 6: Hardening

Run `vendor/bin/pint`, `php artisan test`, `npm run build`. Review route list. Review migration constraints. Review test coverage against every acceptance criterion and edge case in `spec.md`.

## Testing Plan

- Unit tests: `TransferStateMachineTest` — every legal transition passes, every illegal transition throws domain exception.
- Unit tests: `TransferDiscrepancyTest` — verifies discrepancy math for partial, zero, and full receipt.
- Feature tests: `TransferCreateTest` — create, duplicate idempotency, conflict, cross-tenant rejection.
- Feature tests: `TransferAddItemsTest` — add items to valid states, rejected states, unknown SKU, zero qty.
- Feature tests: `TransferShipTest` — ship from Processing, insufficient on_hand, wrong state, retry idempotency.
- Feature tests: `TransferReceiveTest` — full receipt, partial receipt with discrepancy, over-receipt rejection, wrong state, retry.
- Feature tests: `TransferCancelTest` — cancel Pending, cancel Processing, cancel InTransit (with reversal), cancel Completed (rejected), double-cancel (rejected).
- Feature tests: `TransferReadTest` — retrieve transfer, 404 on missing, cross-tenant 404.

## Verification Commands

Run after implementation:

```bash
vendor/bin/pint
php artisan test
npm run build
```

If dependencies changed:

```bash
composer validate
npm ls
```

## Risks and Mitigations

- Risk: `in_transfer` and `incoming` diverge from ledger reality if a writer skips `BalanceProjector`.
  Mitigation: All balance updates go through `BalanceProjector`. Replay verification (from M001) can detect drift.
- Risk: Concurrent ship operations at the same origin drain on_hand below zero.
  Mitigation: Row-lock the origin `inventory_balances` row inside the transaction, mirroring M002.
- Risk: Cancellation reversal writes a receipt without a prior shipment entry in edge cases.
  Mitigation: `TransferStateGuard` ensures we are in InTransit (which requires a `shipment_entry_id`) before writing the reversal.
- Risk: Discrepancy AdjustOut for 0 units (received == expected).
  Mitigation: `TransferReceiptWriter` only writes the AdjustOut when `expected_qty - received_qty > 0`.
- Risk: SQLite does not support partial indexes or some CHECK constraint syntax.
  Mitigation: Write constraints as basic CHECK clauses; guard partial indexes with a database driver check.

## Exit Review

M3 is complete when:

- All tasks in `tasks.md` are marked complete.
- Transition matrix unit tests cover every cell.
- Ledger balance tests confirm `in_transfer`, `incoming`, and `on_hand` projections.
- Discrepancy tests confirm `TRANSFER_DISCREPANCY` entries.
- Cancellation reversal tests confirm compensating receipt at origin.
- M4 channel policy work can start without changing M3 transfer schema or ledger semantics.
