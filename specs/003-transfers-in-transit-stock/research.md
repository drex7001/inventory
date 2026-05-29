# Research Notes: Transfers + In-Transit Stock

Status: Draft

## Decision: Typed String-Enum State Machine, Not Raw Integers

Rationale:

The prior domain explicitly documented the legacy pain: the CodeIgniter app encoded transfer states as raw integers (10, 50, 80, 120) and compared them throughout the codebase. The consequence was that nothing stopped application code from writing integer 99 or skipping from 10 to 80. Every consumer of the state had to know the magic numbers, and adding a new state required auditing the entire codebase for missing branches. The Rust domain (crates/inventory-core/src/transfer.rs) introduced a typed enum and a `can_transition_to` matrix as the explicit remedy, documented in its comment as "Article XIII of the constitution."

This milestone carries that rule forward into PHP. PHP 8.1 backed enums and Laravel string casts give the same compile/type-error guarantee: a string that is not a valid `TransferState` case will fail at the enum cast boundary before any business logic runs. Every controller, service, and test works with typed values, not strings that happen to be compared to literals.

Rejected alternative: map the integer states (10/50/80/120) into the new service for backward compatibility with legacy export formats. Rejected because maintaining the integer encoding in new code re-introduces the same silent-state-gap problem. If a legacy format requires integers, a thin serialisation adapter at the API boundary is the correct place to translate, not the domain model.

Legacy pain it fixes: operators could previously import stock_transfers rows with state 99 from a spreadsheet; the system would silently store them and no transfer lifecycle operation would work. The typed enum rejects unknown states at the request validation layer.

## Decision: Ledger Holds the Truth; Transfer Row Holds State and Back-References

Rationale:

The same principle established in Milestone 001 applies here. The transfer row is not the source of truth for stock quantities. If the transfer row were deleted or corrupted, the ledger entries that reference the same `correlation_id` would still be sufficient to reconstruct what moved and when. The `shipment_entry_id` and `receipt_entry_id` columns on the transfer row are back-references, not authoritative records.

This design was explicit in the Rust domain comment: "The ledger holds the truth (the TransferShipment + TransferReceipt entries); this struct holds the workflow state and the references back to those entries." The Laravel implementation preserves that separation.

Rejected alternative: store expected and actual quantities in a separate `transfer_receipts` table instead of using ledger entries. Rejected because this creates a second truth for the same fact and breaks the M001 invariant that all stock changes are auditable through `stock_ledger_entries`.

Legacy pain it fixes: the CodeIgniter model had a `stock_transfers` table with mutable quantity columns that could be edited after the fact. There was no audit trail for corrections to a transfer. The ledger-backed model means every quantity change produces an immutable entry.

## Decision: Strict Transition Matrix — No State Skipping, No Self-Transitions

Rationale:

The transition matrix is the contract. Enforcing it as a pure function (`TransferStateGuard`) that can be tested in complete isolation from the database provides two guarantees: first, that the tests cover every cell (25 cells for a 5-state machine); second, that no service can accidentally skip states because the guard is called before any database write.

The Rust implementation showed this in its test suite: `cannot_skip_states`, `cannot_self_transition`, `completed_cannot_transition_anywhere`, and `cancelled_cannot_transition_anywhere` are individual named test cases. The PHP test mirroring these cases produces the same guarantees on the Laravel side.

The specific illegal paths that matter in practice:
- Pending → InTransit (operator pressed "ship" before adding items).
- Pending → Completed (operator tried to shortcut).
- InTransit → Processing (reversal attempted through state machine rather than ledger).
- Completed → Cancelled (can't cancel received stock; it is already in the destination's on_hand).
- Cancelled → anything (dead end; corrective action must be a new transfer or an adjustment).

Rejected alternative: a permissive guard that allows any transition and relies on the application to "know" which ones are valid. Rejected because silent acceptance of illegal transitions was exactly the legacy bug this milestone is designed to eliminate.

## Decision: Ship Writes a Ledger Entry; Add-Items Does Not

Rationale:

Items are planned, not committed. Adding a line to a transfer is a workflow gesture that says "I intend to move this." Physical departure from the origin is the event that has stock impact. Writing a ledger entry at add-items time would require a compensating entry if items were later changed or removed, adding complexity for no operational benefit.

The Rust migration comment is explicit: "Line items planned for the transfer. Adding an item before shipment is a workflow concern, not a stock movement — the ledger sees nothing until the shipment is recorded. `qty` is what's planned; reconciliation happens at receipt time."

Rejected alternative: lock the planned quantity at origin as a soft reservation when items are added. This would require the reservation infrastructure from M002 to be extended for a new source type, and would introduce a two-phase lock (reservation then shipment-write) for transfers. The simpler model is to check and deduct at shipment time under a row lock, which is already the M002 concurrency posture.

Legacy pain it fixes: the old system sometimes showed items as "in transfer" before any physical movement had occurred because the transfer record was created with items in an `open` state. This caused storefronts to show reduced availability for stock that had not left the warehouse yet.

## Decision: TransferReceipt at Origin for Cancellation Reversal, Not Ledger Edit

Rationale:

The ledger is append-only. If a transfer is cancelled after shipment, the `transfer_shipment` entry at origin cannot be deleted or negated in-place. The correct mechanism is a compensating `transfer_receipt` at the origin with a positive quantity delta, recorded under the same `correlation_id`. This produces a complete audit trail: an inspector can see the original shipment, the cancellation event, and the reversal entry as three linked rows in the ledger.

Sharing `correlation_id` across the entire transfer lifecycle (shipment, receipt or reversal, discrepancy adjustments) is the key: any query filtering by `correlation_id` on `stock_ledger_entries` returns the complete picture for that transfer.

Rejected alternative: use a negative `transfer_shipment` entry as the reversal. Rejected because negative entries of the same movement type are ambiguous: was this a reversal or was it a second shipment of negative quantity? Using `transfer_receipt` at origin makes the type meaningful: "something arrived back at this location."

Legacy pain it fixes: the CodeIgniter cancel logic set the transfer state to cancelled but did not always write any corrective entry, leaving the origin location with a permanently reduced stock count that could only be fixed by a manual adjustment with no link back to the original transfer.

## Decision: AdjustOut with TRANSFER_DISCREPANCY for Missing Units on Receive

Rationale:

When received_qty < expected_qty for a line, the destination location physically received fewer units than the transfer planned. The correct balance for the destination is the quantity actually received. The missing units are a separate fact: something was lost, damaged, or miscounted in transit. Silently receiving the lower quantity without writing an explanatory entry would leave the origin having shipped N units while the destination only received M, with no record of the discrepancy.

Writing a separate `AdjustOut` entry with `reason_code = TRANSFER_DISCREPANCY` and the same `correlation_id`:
- Keeps the destination `on_hand` truthful (only the received quantity is added).
- Creates an auditable trail for the missing units.
- Uses the existing `reason_code` mechanism from M001 rather than introducing a new movement type.
- Keeps `in_transfer` at origin correct: the shipment entry moved N units, the receipt entry at origin (via the `BalanceProjector` cross-location projection) accounts for N units, and the discrepancy is a named write-off at the destination.

Rejected alternative: auto-correct the shipment quantity retroactively. Rejected because the ledger is append-only; retroactive correction would require editing a historical entry.

Rejected alternative: write a `transfer_receipt` for the received quantity and leave the remainder as a perpetual `in_transfer` balance. Rejected because it would require a separate process to eventually clear the phantom in-transit stock and adds operational complexity.

Legacy pain it fixes: the old system had no formal discrepancy mechanism for transfers. Operators would manually adjust the origin stock down and the destination stock up, disconnecting the adjustment from the originating transfer and making root-cause analysis impossible.

## Decision: Incoming Field as a Soft Projection on Destination Balance

Rationale:

`incoming` tells the destination operator and any storefront allocation rule how many units are on their way and expected to arrive. It is not a ledger-driven field in the same sense as `on_hand` because there is no single ledger entry whose `quantity_delta` corresponds to "this transfer is now heading here." Instead, the service layer increments `incoming` when a transfer enters InTransit and decrements it when the transfer closes (Completed or Cancelled).

This is deliberately a "soft" projection: it can be reconstructed by summing `qty` from `inventory_transfer_items` for all transfers in `in_transit` state targeting the destination. It is stored on `inventory_balances` so reads remain fast without a subquery.

The `incoming` field is exposed in the balance response so Milestone 004 channel policies can use it for storefront allocation decisions (e.g., "show available + incoming as displayable stock for a pre-order channel").

Rejected alternative: derive `incoming` purely from a subquery on every balance read. Rejected because this makes reads expensive at scale and cannot be covered by the existing `inventory_balances` index.

## Decision: Optional serial_number on Transfer Items, No Enforcement Until M006

Rationale:

Serialized SKUs need one row per serial per transfer line, and the serial number must be stored to enable unit-level tracking. However, full enforcement (ensuring the unit exists in `inventory_units`, preventing a serial from being transferred if it is already committed elsewhere) requires the `inventory_units` model from Milestone 006. Adding the column now and deferring validation avoids a schema migration when M006 arrives.

This mirrors the M001 decision for tracking type: "Model serial and batch tracking, enforce quantity behavior only."

Rejected alternative: block serial_number entirely until M006. Rejected because operators with serialised stock would be unable to use transfers at all, and a schema change in M006 would be more disruptive than a nullable column already in place.

## Open Questions

- Should `incoming` be decremented at the destination only on transfer close, or also on discrepancy (where not all expected units arrived)?
  Current answer: decrement by the full expected qty on close, regardless of discrepancy, because the transfer is closed and no more units are in transit. The AdjustOut handles the balance shortfall independently.
- Should partial shipment (shipping a subset of planned items) be a M003 requirement or deferred?
  Current answer: deferred. All items ship together in M003. Partial shipment requires a more complex state model (items have individual states) and is not required for the first transfer milestone.
- Should transfers support a `notes` or free-text field per item line for receiving annotations?
  Current answer: out of scope. Operators can use `cancel_reason` on the header or `metadata` on the ledger entry.
- What is the maximum number of item lines per transfer? Should the API enforce a cap?
  Current answer: no hard cap in M003. Add pagination to the item list in the read endpoint to bound response size.
