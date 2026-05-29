# Milestone 003: Transfers + In-Transit Stock

Status: Draft
Created: 2026-05-29
Target application: Laravel 13 inventory service
Depends on: Milestone 001 (Core Truth + Shadow Parity), Milestone 002 (Reservations + Checkout Safety)

## Objective

Add inter-warehouse and inter-store stock transfer capability so the service can track stock in transit between locations without losing visibility or allowing double-counting.

This milestone makes the service the authoritative source for in-transit quantity by writing ledger entries at shipment and receipt, projecting the `in_transfer` and `incoming` balance fields, and enforcing a typed transfer state machine that prevents illegal transitions.

## Source Context

The prior Rust workspace (deleted from the working tree; recoverable at git HEAD) contained a fully designed transfer domain in `crates/inventory-core/src/transfer.rs`, the handler stubs in `crates/inventory-api/src/handlers/transfers.rs`, and the `20260601009000_transfers.up.sql` migration. The domain rules from those files are canonical and are carried forward here without modification. The implementation language is Laravel, not Rust.

## Problem

TES moves stock between warehouses and stores regularly. Without an explicit transfer state machine and ledger-backed shipment and receipt writes, the system cannot:

- Show what is currently in transit and from which origin.
- Prevent origin stock from being double-sold while it is physically on the road.
- Detect receiving discrepancies and record them as auditable adjustments.
- Reverse a shipment safely when a transfer is cancelled mid-flight.

The legacy CodeIgniter system encoded transfer states as raw integers (10, 50, 80, 120) compared throughout the codebase. Any integer could be stored; a forgotten state was a silent data bug. The typed state machine introduced in this milestone makes an unhandled transition a validation error caught before any database write.

## Outcome

At the end of this milestone:

- Warehouse operators can create a transfer, add items, ship, receive, and cancel through the API.
- Shipping a transfer deducts `on_hand` and increments `in_transfer` at the origin location via a `transfer_shipment` ledger entry.
- Receiving a transfer increments `on_hand` and decrements `in_transfer` at the destination via a `transfer_receipt` ledger entry, and writes a `TRANSFER_DISCREPANCY` adjustment for any missing units.
- Cancelling a transfer that has been shipped writes a compensating `transfer_receipt` back at the origin to reverse the `in_transfer` balance.
- The `incoming` balance field on destination reflects open inbound transfers not yet received.
- All state transitions are validated against the typed matrix; illegal transitions return a machine-readable error.
- Tests cover every legal transition, every illegal transition, and the full ledger effect of ship, receive, cancel, and discrepancy flows.

## In Scope

- Transfer header (`inventory_transfers` table) and line items (`inventory_transfer_items` table).
- Transfer state machine: Pending, Processing, InTransit, Completed, Cancelled.
- Legal transition matrix and enforcement service.
- `transfer_shipment` and `transfer_receipt` movement types added to the ledger.
- Origin balance: `on_hand` decreases, `in_transfer` increases at ship time.
- Destination balance: `on_hand` increases, `in_transfer` decreases at receive time.
- `incoming` balance field on destination for open inbound transfers.
- Receiving discrepancy flow: `AdjustOut` with `TRANSFER_DISCREPANCY` reason for missing units.
- Cancellation reversal: compensating `transfer_receipt` at origin when cancelling from InTransit.
- Per-transition idempotency keys (ship, receive, cancel).
- Optional `serial_number` on transfer item lines (full serialized enforcement deferred to Milestone 006).
- Transfer read endpoint: GET /api/inventory/transfers/{id}.
- Pest tests for all domain rules, ledger effects, and API behaviour.
- SQLite-compatible migrations.

## Out of Scope

- Serialized unit enforcement (inventory_units tracking). Deferred to Milestone 006.
- Batch tracking on transfer lines. Deferred to Milestone 006.
- Partial shipment (ship fewer than planned items). All items ship together in M3.
- PO-backed inbound receipts without a transfer header.
- Multi-leg transfers (A → B → C chain).
- Transfer approval workflows or two-person authorisation.
- Channel/storefront sync of `in_transfer` changes.
- GraphQL transfer mutations.
- Postgres RLS for transfer tables. Kept SQLite-portable.
- Production cutover from legacy transfer writes.

## Success Criteria

- `php artisan test` passes with database-backed transfer tests.
- `npm run build` passes after any Vite or asset changes.
- `vendor/bin/pint` reports clean formatting after implementation.
- Every mutating transition requires an idempotency key and returns the same result on retry.
- The full transition matrix is tested: every legal pair passes, every illegal pair is rejected.
- Shipping a transfer decrements origin `on_hand` and increments origin `in_transfer`.
- Receiving a transfer increments destination `on_hand` and decrements destination `in_transfer`.
- A discrepancy on receive writes a separate `AdjustOut` entry with `TRANSFER_DISCREPANCY`.
- Cancelling after shipment writes a compensating `transfer_receipt` back at origin.
- A cancelled transfer cannot be shipped, received, or cancelled again.
- A completed transfer cannot be transitioned to any other state.
- Cross-tenant location references are rejected.

## Milestone Boundary

This milestone stops at ledger-backed transfers between locations within the same tenant. The next milestone (004 Channel Policies) builds on the stable `in_transfer` and `incoming` balance fields to drive storefront allocation rules.
