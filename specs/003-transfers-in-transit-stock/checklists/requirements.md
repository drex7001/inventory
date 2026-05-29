# Requirements Checklist: Transfers + In-Transit Stock

Status: Draft

## Spec Quality

- [ ] No implementation-only detail appears in user story acceptance criteria.
- [ ] Every user story has testable acceptance criteria.
- [ ] Every functional requirement has a stable identifier (FR-001..FR-025).
- [ ] Every non-functional requirement is measurable or reviewable.
- [ ] Out-of-scope items are explicit.
- [ ] Assumptions are documented.
- [ ] Edge cases are documented.

## State Machine Completeness

- [ ] All five states are defined: Pending, Processing, InTransit, Completed, Cancelled.
- [ ] The full 5×5 transition matrix is reproduced in spec.md (legal/illegal/self cells).
- [ ] Completed is marked terminal.
- [ ] Cancelled is marked terminal.
- [ ] Self-transitions are explicitly illegal for all states.
- [ ] State skipping is explicitly illegal (Pending → InTransit, Pending → Completed, etc.).
- [ ] Cancel is legal from Pending, Processing, and InTransit only.
- [ ] The lifecycle diagram is present in spec.md.

## Transition Test Coverage (must map 1-to-1 with tasks.md T006-T010)

- [ ] Pending → Processing: legal.
- [ ] Pending → InTransit: illegal.
- [ ] Pending → Completed: illegal.
- [ ] Pending → Cancelled: legal.
- [ ] Pending → Pending: illegal (self).
- [ ] Processing → InTransit: legal.
- [ ] Processing → Completed: illegal.
- [ ] Processing → Cancelled: legal.
- [ ] Processing → Pending: illegal.
- [ ] Processing → Processing: illegal (self).
- [ ] InTransit → Completed: legal.
- [ ] InTransit → Cancelled: legal.
- [ ] InTransit → Pending: illegal.
- [ ] InTransit → Processing: illegal.
- [ ] InTransit → InTransit: illegal (self).
- [ ] Completed → Pending: illegal.
- [ ] Completed → Processing: illegal.
- [ ] Completed → InTransit: illegal.
- [ ] Completed → Completed: illegal (self).
- [ ] Completed → Cancelled: illegal.
- [ ] Cancelled → Pending: illegal.
- [ ] Cancelled → Processing: illegal.
- [ ] Cancelled → InTransit: illegal.
- [ ] Cancelled → Completed: illegal.
- [ ] Cancelled → Cancelled: illegal (self).

## Ledger Effect Completeness

- [ ] Ship writes `transfer_shipment` at origin: on_hand decreases, in_transfer increases.
- [ ] Ship stores `shipment_entry_id` on the transfer row.
- [ ] Receive writes `transfer_receipt` at destination: on_hand increases.
- [ ] Receive decrements `incoming` at destination.
- [ ] Receive decrements `in_transfer` at origin (via BalanceProjector cross-location rule).
- [ ] Receive stores `receipt_entry_id` on the transfer row.
- [ ] Discrepancy receive writes `AdjustOut` with `TRANSFER_DISCREPANCY` for missing units.
- [ ] Discrepancy AdjustOut shares `correlation_id` with the transfer.
- [ ] Cancel from InTransit writes compensating `transfer_receipt` at origin.
- [ ] Compensating receipt shares `correlation_id` with the original `transfer_shipment`.
- [ ] Cancel from Pending writes no ledger entry.
- [ ] Cancel from Processing writes no ledger entry.
- [ ] Add-items writes no ledger entry.

## Balance Field Completeness

- [ ] `in_transfer` column added to `inventory_balances` (or already added in M002).
- [ ] `incoming` column added to `inventory_balances` (or already added in M002).
- [ ] `in_transfer` is incremented at ship, decremented at receive or cancellation reversal.
- [ ] `incoming` is incremented when transfer enters InTransit, decremented when it closes.
- [ ] Neither `in_transfer` nor `incoming` can be negative.
- [ ] Balance response includes `in_transfer` and `incoming`.
- [ ] `sellable` derivation in data-model.md is updated if `in_transfer`/`incoming` affect it.

## Idempotency Completeness

- [ ] Create-transfer uses `Idempotency-Key` header.
- [ ] Ship uses `idempotency_key` in request body.
- [ ] Receive uses `idempotency_key` in request body.
- [ ] Cancel uses `idempotency_key` in request body.
- [ ] Identical payload retry returns original result for each mutating operation.
- [ ] Changed payload retry returns `inventory.idempotency_conflict` for each mutating operation.

## API Contract Completeness

- [ ] All six endpoints are documented in contracts/api.md.
- [ ] Request bodies are valid JSON examples.
- [ ] Response bodies are valid JSON examples.
- [ ] Idempotent replay response is shown for write endpoints.
- [ ] All error codes are in the error code reference table.
- [ ] HTTP status codes are specified.
- [ ] Balance response `in_transfer` and `incoming` fields are documented.
- [ ] Discrepancy response shape is documented including `adjust_entry_id`.
- [ ] Cancellation reversal `reversal_entry_id` is in the response.

## Data Model Completeness

- [ ] `inventory_transfers` table is fully described with all columns, constraints, and indexes.
- [ ] `inventory_transfer_items` table is fully described.
- [ ] `from_location_id <> to_location_id` constraint is documented.
- [ ] State string enum values are listed.
- [ ] `transfer_shipment` and `transfer_receipt` movement types are listed.
- [ ] SQLite portability of all constraints is noted.
- [ ] Deferred areas (serialized enforcement, RLS) are listed.

## Edge Case Coverage

- [ ] Ship with insufficient on_hand.
- [ ] Receive into non-InTransit state.
- [ ] Receive with over-receipt.
- [ ] Receive with partial quantities and discrepancy.
- [ ] Cancel Completed (rejected).
- [ ] Double-cancel (rejected).
- [ ] Double-ship (via state machine rejection).
- [ ] Double-receive (via state machine rejection).
- [ ] Retry ship with same idempotency key.
- [ ] Retry receive with same idempotency key.
- [ ] Retry cancel with same idempotency key.
- [ ] Cross-tenant location on create.
- [ ] Cross-tenant SKU on add-items.
- [ ] from_location equals to_location.
- [ ] Transfer with no items attempting to ship.

## Implementation Readiness

- [ ] Schema tables and indexes are listed in data-model.md.
- [ ] Target Laravel files are listed in plan.md.
- [ ] Test strategy is listed in plan.md and tasks.md.
- [ ] Verification commands are listed in plan.md.
- [ ] SQLite test compatibility is considered.
- [ ] Deferred areas are listed in data-model.md and milestone.md.
- [ ] M001 and M002 dependency boundary is documented.
- [ ] M004 next-milestone boundary is documented.

## Milestone Exit

- [ ] `php artisan test` passes.
- [ ] `vendor/bin/pint` passes.
- [ ] `npm run build` passes if frontend or build files changed.
- [ ] All 25 transition matrix test cases pass (legal and illegal).
- [ ] Ship ledger effect tests pass.
- [ ] Receive ledger effect tests pass.
- [ ] Discrepancy `AdjustOut` tests pass.
- [ ] Cancellation reversal tests pass.
- [ ] Balance reads include `in_transfer` and `incoming`.
- [ ] M4 channel policy work can start without changing M3 transfer schema or ledger semantics.
