# Feature Specification: Transfers + In-Transit Stock

Feature: Transfers + In-Transit Stock
Status: Draft
Created: 2026-05-29
Milestone: 003

## Overview

Add inter-location stock transfer capability. A transfer moves physical stock from an origin location to a destination location through a typed, validated state machine. The ledger is the source of truth: the transfer header carries only workflow state and back-references to the ledger entries written at shipment and receipt. Balance projections for `in_transfer` and `incoming` are derived from those entries, keeping them as rebuildable as `on_hand`.

The feature is API-first. No admin UI is required for this milestone.

## Why This Milestone

Milestones 001 and 002 proved that the ledger can track physical receipts and reserve stock for checkout. The missing piece is movement between locations. Without a transfer domain:

- Stock disappears from origin at shipment time but does not appear anywhere at destination until a manual adjustment arrives later, creating a visibility gap.
- Operators must use ad-hoc adjustments at both ends, which break the audit trail because neither entry knows about the other.
- The legacy system's integer-state transfers (10/50/80/120) had no enforcement: a bug could write state 80 without ever passing through 50, and no check would catch it.

This milestone closes that gap by making in-transit stock a first-class ledger concept with a validated transition path.

## Users

- Warehouse operator: initiates a transfer, confirms items, marks stock as shipped, confirms receipt at destination.
- Inventory lead: reviews transfer history and `in_transfer` balances to reconcile end-of-day stock.
- Integrating service: reads transfer state and balance fields (`in_transfer`, `incoming`) to display availability.

## User Stories

### US1: Create a Transfer

As a warehouse operator, I need to create a transfer header so I can plan a stock movement between two locations before adding items.

Acceptance criteria:

- Given valid from-location, to-location, actor, and idempotency key, the system creates a transfer in Pending state.
- Given from-location equal to to-location, the system rejects the request.
- Given a location code that belongs to a different tenant, the system rejects the request.
- Given a duplicate idempotency key with an identical payload, the system returns the original transfer.
- Given a duplicate idempotency key with a different payload, the system returns a conflict error.

### US2: Add Items to a Transfer

As a warehouse operator, I need to add SKU line items to a transfer so the system knows what stock is expected to move.

Acceptance criteria:

- Given a transfer in Pending or Processing state, the system accepts item lines and transitions the transfer to Processing if it was Pending.
- Given a transfer in InTransit, Completed, or Cancelled state, the system rejects the request.
- Given a zero or negative quantity, the system rejects the line.
- Given an unknown SKU code, the system rejects the line.
- Given a SKU that belongs to a different tenant, the system rejects the line.
- Given a `serial_number` value on a line, the system stores it on the item row for audit purposes.
- Adding items does not write any ledger entry.

### US3: Ship a Transfer

As a warehouse operator, I need to mark a transfer as shipped so the system records the stock departure from the origin location.

Acceptance criteria:

- Given a transfer in Processing state, the system transitions it to InTransit.
- Given a transfer in any other state, the system rejects the transition with `inventory.transfer_invalid_transition`.
- Given insufficient `on_hand` at the origin location for any item line, the system rejects the shipment with `inventory.insufficient_on_hand_at_origin`.
- Given a successful shipment, the system writes one `transfer_shipment` ledger entry per item line at the origin location: `on_hand` decreases, `in_transfer` increases.
- Given a successful shipment, the system stores the shipment ledger entry id(s) on the transfer.
- Given the same idempotency key on retry, the system returns the same result without writing additional ledger entries.

### US4: Receive a Transfer

As a warehouse operator, I need to record receipt at the destination so the system adds the stock to the destination location.

Acceptance criteria:

- Given a transfer in InTransit state, the system transitions it to Completed.
- Given a transfer in any other state, the system rejects the transition with `inventory.transfer_invalid_transition`.
- Given a full receipt with no discrepancies, the system writes one `transfer_receipt` ledger entry per item line at the destination location: `on_hand` increases, `in_transfer` decreases.
- Given received quantity less than expected for a line, the system writes a `transfer_receipt` for the received quantity and a separate `AdjustOut` entry with reason code `TRANSFER_DISCREPANCY` for the missing units at the destination.
- Given received quantity greater than expected for a line, the system rejects the receipt with `inventory.over_receipt`.
- Given the same idempotency key on retry, the system returns the same result.

### US5: Cancel a Transfer

As a warehouse operator, I need to cancel a transfer so the system reverses any ledger effects that have already been written.

Acceptance criteria:

- Given a transfer in Pending or Processing state, the system transitions it to Cancelled with no ledger effect.
- Given a transfer in InTransit state, the system transitions it to Cancelled and writes a compensating `transfer_receipt` back at the origin location under the same `correlation_id`, restoring `on_hand` and clearing `in_transfer`.
- Given a transfer in Completed or Cancelled state, the system rejects the transition with `inventory.transfer_invalid_transition`.
- Given the same idempotency key on retry, the system returns the same result.

### US6: Read a Transfer

As an integrating service, I need to read the current state and item list for a transfer so downstream tools can display transfer progress.

Acceptance criteria:

- Given a valid transfer id and matching tenant, the system returns the transfer header, state, item lines, and references to shipment and receipt ledger entries where applicable.
- Given a transfer id that does not exist or belongs to a different tenant, the system returns 404.

## Functional Requirements

- FR-001: The system MUST enforce a typed transfer state machine with five states: Pending, Processing, InTransit, Completed, Cancelled.
  Why: The legacy CodeIgniter app encoded these states as raw integers (10/50/80/120) compared throughout the codebase. Any integer could be written, leaving unhandled states as silent data bugs. A typed enum makes an unhandled state a validation error before any write.
- FR-002: The system MUST reject any state transition not in the legal transition matrix.
  Why: Strict enforcement prevents operations like receiving a transfer that was never shipped, or shipping a completed transfer.
- FR-003: Completed and Cancelled states MUST be terminal: no further transitions are accepted.
  Why: A completed transfer has balanced ledger effects on both sides. Allowing re-transition would break ledger integrity.
- FR-004: Self-transitions MUST be rejected for every state.
  Why: A no-op transition is either a client bug or a replay that should be handled via idempotency, not state mutation.
- FR-005: The system MUST require `from_location_id` and `to_location_id` to be distinct.
  Why: A transfer to the same location has no physical meaning and would produce paired ledger entries that cancel each other with no audit value.
- FR-006: Both locations on a transfer MUST belong to the same tenant as the transfer.
  Why: Cross-tenant location references would allow a tenant to see or affect another tenant's stock.
- FR-007: Adding items MUST NOT write any ledger entry.
  Why: Items are planned, not yet moved. Ledger effects begin at shipment time.
- FR-008: Shipping MUST write a `transfer_shipment` ledger entry at the origin location for each item line.
  Why: The ledger is the source of truth. The balance projection for `on_hand` and `in_transfer` at origin is derived from this entry.
- FR-009: Receiving MUST write a `transfer_receipt` ledger entry at the destination location for each item line.
  Why: The ledger is the source of truth. The balance projection for `on_hand` and `in_transfer` at destination is derived from this entry.
- FR-010: The system MUST project `in_transfer` on origin balance: incremented by `transfer_shipment`, decremented when the matching `transfer_receipt` is written at origin or a cancellation reversal is recorded.
  Why: `in_transfer` lets operators and storefronts see exactly how many units are physically on the road.
- FR-011: The system MUST project `incoming` on destination balance: incremented when a transfer enters InTransit targeting that destination, decremented when the receipt is written.
  Why: `incoming` lets the destination operator know what to expect and lets planning tools include near-future stock.
- FR-012: Shipping MUST be rejected if `on_hand` at the origin would go negative for any item line.
  Why: Prevents creating a phantom stock position where more units are in transit than were ever received at origin.
- FR-013: On receive, if received_qty < expected_qty for a line, the system MUST write a separate `AdjustOut` at the destination with reason code `TRANSFER_DISCREPANCY`.
  Why: The AdjustOut keeps both locations' balances truthful: the destination receives only what physically arrived, and the discrepancy is auditable as a named reason rather than an unexplained balance gap.
- FR-014: On receive, over-receipt (received_qty > expected_qty) MUST be rejected.
  Why: The system has no originating ledger entry for the extra units; accepting them would create stock without a shipment source. Over-receipts should be handled as a separate receipt or adjustment.
- FR-015: Cancelling from InTransit MUST write a compensating `transfer_receipt` at the origin under the same `correlation_id` as the original shipment.
  Why: The ledger is append-only; the `transfer_shipment` entry cannot be deleted or edited. A compensating entry on the same correlation_id makes the reversal fully traceable and keeps `in_transfer` at zero after cancellation.
- FR-016: Each mutating transition (ship, receive, cancel) MUST carry its own idempotency key.
  Why: Retries on unreliable connections must not produce duplicate ledger entries.
- FR-017: Retrying a mutating transition with the same idempotency key MUST return the original result.
  Why: Identical to M001 idempotency rule; the guarantee must extend to transfer operations.
- FR-018: Retrying with the same idempotency key but a different payload MUST return a conflict error.
  Why: A changed payload on retry indicates a client bug, not a network retry.
- FR-019: The `transfer_items` table MUST accept an optional `serial_number` per line.
  Why: Serialized SKUs need a serial-per-line model now so M006 can enforce unit tracking without a schema change. Storage without enforcement is the correct boundary.
- FR-020: Every transfer write MUST record an actor.
  Why: Consistent with the M001 ledger attribution requirement; transfers are stock writes.
- FR-021: Transfer state MUST be stored as a string enum, not a raw integer.
  Why: The legacy integer encoding (10/50/80/120) made every state comparison a potential off-by-one and required comments to decode. A named string is self-documenting and portable across databases.
- FR-022: All timestamps MUST be stored in UTC.
  Why: Consistent with the M001 domain invariant.
- FR-023: Migrations MUST run against SQLite for test execution.
  Why: The test suite uses SQLite in memory; the transfer schema must be compatible.
- FR-024: The `shipment_entry_id` on the transfer row MUST be set when the transfer enters InTransit.
  Why: Back-referencing the ledger entry lets any read query trace the exact balance change that corresponds to this shipment without a join-heavy scan.
- FR-025: The `receipt_entry_id` on the transfer row MUST be set when the transfer enters Completed.
  Why: Same traceability guarantee for the receive side.

## Non-Functional Requirements

- NFR-001: Transfer state transition logic must be testable without HTTP.
- NFR-002: Controllers must delegate state machine logic and ledger writes to services or actions.
- NFR-003: The implementation must reuse the M001 `LedgerWriter` and `BalanceProjector` services without forking them.
- NFR-004: The implementation must reuse the M002 row-lock concurrency posture when acquiring the origin balance for a shipment check.
- NFR-005: Transfer reads must be bounded or paginated at the line-item level.
- NFR-006: The API must return machine-readable error codes for all transfer-specific domain errors.
- NFR-007: The implementation should favour Laravel conventions over custom framework code.

## Transfer State Machine

### Legal Transition Matrix

```text
                            To
From            Pending  Processing  InTransit  Completed  Cancelled
---------------------------------------------------------------------------
Pending           --       YES         NO         NO         YES
Processing        NO       --          YES        NO         YES
InTransit         NO       NO          --         YES        YES
Completed         NO       NO          NO         --         NO
Cancelled         NO       NO          NO         NO         --
```

Legend: YES = legal, NO = illegal, -- = self-transition (always illegal).

### Lifecycle Diagram

```text
                        cancel()
  Pending ── add_items ──▶ Processing ── ship ──▶ InTransit ── receive ──▶ Completed
     │                         │                      │
     └── cancel ───────────────┴────── cancel ─────────┘
                     (cancel from InTransit writes compensating receipt at origin)
```

### Terminal States

Completed and Cancelled are terminal. No transition is accepted from either state.

## Ledger Effects Summary

| Transition              | Location    | Movement Type       | on_hand | in_transfer | incoming |
|-------------------------|-------------|---------------------|---------|-------------|----------|
| Processing → InTransit  | Origin      | transfer_shipment   | -qty    | +qty        | —        |
| Processing → InTransit  | Destination | (projection only)   | —       | —           | +qty     |
| InTransit → Completed   | Destination | transfer_receipt    | +qty    | —           | -qty     |
| InTransit → Completed   | Origin      | (projection only)   | —       | -qty        | —        |
| InTransit → Cancelled   | Origin      | transfer_receipt    | +qty    | -qty        | —        |
| InTransit → Cancelled   | Destination | (projection only)   | —       | —           | -qty     |
| Receive discrepancy     | Destination | AdjustOut           | -qty    | —           | —        |

Note: `incoming` is decremented at the destination whenever an open inbound transfer closes (receive or cancel), regardless of discrepancy.

## Key Entities

- Transfer: header holding workflow state, location pair, actor, and ledger back-references.
- TransferItem: planned line item (SKU, quantity, optional serial number) attached to a transfer.
- TransferShipment: a ledger entry of movement type `transfer_shipment` written at origin at ship time.
- TransferReceipt: a ledger entry of movement type `transfer_receipt` written at destination at receive time, or at origin for a cancellation reversal.

## Edge Cases

- Ship with insufficient on_hand at origin for one or more item lines.
- Receive into a transfer that is not in InTransit state (already completed, cancelled, or still processing).
- Receive with received_qty greater than expected (over-receipt).
- Receive with partial quantities across multiple lines (some full, some discrepant).
- Cancel from Completed state.
- Cancel from Cancelled state (double-cancel).
- Ship a transfer that was already shipped (double-ship).
- Receive a transfer that was already received (double-receive).
- Retry ship with the same idempotency key.
- Retry receive with the same idempotency key.
- Retry cancel with the same idempotency key.
- Idempotency key reuse with a different payload on ship.
- Cross-tenant location on transfer creation.
- Cross-tenant SKU on add-items.
- from_location_id equal to to_location_id.
- Transfer with no items attempting to ship.
- Transfer created against an inactive location.
- Transfer created against an inactive SKU.

## Assumptions

- M001 ledger writer, balance projector, and idempotency services are stable and will be extended, not replaced.
- M002 row-lock pattern for balance reads during shipment stock checks is available and reused.
- A single `correlation_id` is minted at transfer creation and shared across all ledger entries for that transfer, including cancellation reversals.
- Quantities are integers throughout M3, consistent with M001 and M002.
- Partial shipment (shipping fewer items than planned) is out of scope; all items ship together.
- Serial number storage on item lines is additive: no schema change is needed when M006 enforces it.

## Dependencies

- Milestone 001: `stock_ledger_entries`, `inventory_balances`, `LedgerWriter`, `BalanceProjector`, idempotency enforcement.
- Milestone 002: row-lock concurrency posture; `reserved` and `committed` balance fields already in `inventory_balances`.
- PHP 8.3, Laravel 13, Pest 4.

## Success Metrics

- All M3 automated tests pass.
- Every cell in the legal/illegal transition matrix has a corresponding test.
- Ship and receive ledger effects are reflected in balance reads.
- Discrepancy adjustments carry `TRANSFER_DISCREPANCY` reason code in the ledger.
- Cancellation reversals share the original `correlation_id`.
- No transfer write bypasses the ledger service in tests.
