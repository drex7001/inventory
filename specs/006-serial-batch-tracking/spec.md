# Feature Specification: Serial and Batch Tracking

Feature: Serial and Batch Tracking
Status: Draft
Created: 2026-05-29
Milestone: 006

## Overview

Activate the two deferred tracking modes — `serial` and `batch` — that have existed as schema columns since Milestone 001 but have been treated as dead data. The milestone introduces first-class identity for individual physical units (serial tracking), grouped lot management with expiry dates (batch tracking), and the full 13-state `StockState` lifecycle that replaces the legacy CodeIgniter string-literal state machine.

The feature is API-first. No Blade UI is required for this milestone.

## Why This Milestone

M001 deliberately deferred serial and batch enforcement so the ledger and balance foundations could stabilize first. Three milestones of reservations, transfers, and channel sync have proven those foundations stable. The pressure to activate tracking is now real:

- High-value serialized items (laptops, phones) are already being received; operators need per-unit audit trails and the ability to find where a specific serial number is.
- Perishable and dated goods require FEFO allocation so the oldest batch is always picked first; today that logic lives entirely in warehouse operator memory.
- The `picked`, `packaged`, `quality_control`, `returned_pending`, and `backordered` balance fields have been present in the schema since M001 but are always zero, which means parity reports and drift analysis ignore significant real states.

## Users

- Inventory lead: configures tracking mode per SKU; reviews unit lifecycle history.
- Warehouse operator: scans serial numbers during receive, pick, pack, and return; enters batch/lot data on receipt.
- POS operator: scans serial number at sale; the system validates the unit is `OnHand` and links the sale to that specific unit.
- Integrating service: reads unit state by serial; queries batches by expiry for FEFO fulfilment decisions.
- Engineer/operator: verifies balance projection coverage of all 13 states; confirms replay includes serial/batch breakdowns.

## User Stories

### US1: Configure SKU Tracking Mode

As an inventory lead, I need to configure the tracking mode of a SKU so the system knows whether to enforce individual serial numbers, batch lot numbers, or simple quantity counts.

Acceptance criteria:

- Given a SKU with no ledger history, I can change its tracking mode to `serial`, `batch`, or `quantity`.
- Given a SKU with existing ledger entries, changing tracking mode is rejected with `inventory.tracking_mode_locked`.
- Given tracking mode `serial`, all subsequent receipts for that SKU require a serial number or are rejected with `inventory.serial_required`.
- Given tracking mode `batch`, all subsequent receipts require a batch code and expiry date or are rejected with `inventory.batch_required`.
- Given tracking mode `quantity`, no unit or batch rows are created on receipt.

### US2: Receive Serialized Stock

As a warehouse operator, I need to receive serialized items individually so each physical unit has its own identity and state from the moment it arrives.

Acceptance criteria:

- Given a serialized SKU and one or more serial numbers in the receipt payload, the system creates one `inventory_unit` row per serial number.
- Given a serial number that already exists for the same tenant and SKU, the system rejects the receipt with `inventory.duplicate_serial`.
- Given a successful receipt, each unit starts in `QualityControl` state if the SKU has QC routing enabled, otherwise in `OnHand`.
- Given a successful receipt, one ledger entry is created per unit received, referencing that unit's `unit_id`.
- Given a receipt of a serialized SKU without a serial number, the system rejects with `inventory.serial_required`.

### US3: Receive Batch Stock

As a warehouse operator, I need to receive batch-tracked items with a batch code and expiry date so the system can enforce FEFO allocation when stock is picked later.

Acceptance criteria:

- Given a batch code that already exists for the same tenant, SKU, and batch code, the receipt adds quantity to the existing batch and creates a ledger entry.
- Given a new batch code, the system creates a new `batch` row with the supplied expiry date.
- Given a batch receipt without a batch code, the system rejects with `inventory.batch_required`.
- Given a batch with a past expiry date, the system rejects sale and pick movements with `inventory.batch_expired`, but allows receipt (the operator may be receiving a return).
- Given multiple batches for the same SKU, picking uses FEFO order: the batch with the earliest non-null expiry is allocated first; batches with null expiry are treated as non-expiring and deprioritized.

### US4: Manage the Full Unit Lifecycle

As a warehouse operator, I need to move a serialized unit through quality control, damage classification, loss recording, and shelf placement so every state change is auditable.

Acceptance criteria:

- Given a unit in `QualityControl`, posting a `qc_pass` movement transitions it to `OnHand` and decrements the balance `quality_control` counter.
- Given a unit in `QualityControl`, posting a `qc_fail` movement transitions it to `Damaged` and moves the balance count from `quality_control` to `damaged`.
- Given a unit in `OnHand`, posting a `mark_damaged` movement transitions it to `Damaged`, requires a reason code, and increments the balance `damaged` counter.
- Given a unit in `Damaged`, posting a `mark_undamaged` movement transitions it back to `OnHand` and decrements `damaged`.
- Given a unit in `OnHand`, posting a `mark_lost` movement transitions it to `Lost`, requires a reason code, and increments the balance `lost` counter.
- Given a unit in `Lost`, posting a `mark_found` movement transitions it to `OnHand` and decrements `lost`.
- Given a unit in `OnHand`, posting a `rack` movement records the shelf code on the unit (no balance change).
- Given a unit that has been racked, posting an `unrack` movement clears the shelf code (no balance change).

### US5: Scan a Serial Number

As a POS or warehouse operator, I need to scan a serial number and immediately see the unit's current state, location, and any batch association so I can confirm the unit is available before processing a sale or transfer.

Acceptance criteria:

- Given a valid serial number for the tenant, `GET /api/inventory/units/scan?serial={serial}` returns the unit including state, location, sku_code, batch_code, and expiry.
- Given a serial number not found for the tenant, the endpoint returns `404` with `inventory.unit_not_found`.
- Given a unit in any state other than `OnHand`, the response body includes `available: false` and the current state name so the operator knows why the unit cannot be sold.

### US6: Enforce Serialized Transfers

As a warehouse operator, I need the transfer system to validate that a specific unit is physically present at the source location and in a transferable state before the transfer shipment is recorded.

Acceptance criteria:

- Given a transfer item line referencing a `unit_id`, the unit's `location_id` must match the transfer's `from_location_id` or the transfer is rejected with `inventory.unit_wrong_location`.
- Given a transfer item line referencing a `unit_id` in a state other than `OnHand` or `Reserved`, the transfer shipment is rejected with `inventory.unit_wrong_state`.
- Given a successful transfer shipment, the unit's state transitions to `InTransfer` and its `location_id` is updated to reflect in-transit.
- Given a successful transfer receipt at the destination, the unit's state transitions to `OnHand` and its `location_id` is updated to the destination location.

### US7: Returned Pending Inspection Flow

As a warehouse operator, I need units returned from customers to enter a `ReturnedPendingInspection` state so they are not immediately resold before a quality check.

Acceptance criteria:

- Given a `customer_return_receipt` movement for a serialized SKU, the unit transitions to `ReturnedPendingInspection`.
- Given a unit in `ReturnedPendingInspection`, a `qc_pass` movement transitions it to `OnHand`.
- Given a unit in `ReturnedPendingInspection`, a `qc_fail` movement transitions it to `Damaged`.
- The balance `returned_pending` counter increments on customer return receipt and decrements on QC decision.

### US8: Backorder Accounting

As an inventory lead, I need backorder demand to be visible in the balance so available-to-promise calculations account for demand that exceeds current stock.

Acceptance criteria:

- A `backordered` movement increments the `backordered` balance field.
- A `backorder_release` movement decrements `backordered` and increments `committed`.
- The `backordered` field does not reduce `on_hand`; it is a demand signal only.
- Backordered balances appear in the balance read API response.

## Functional Requirements

- FR-001: The system MUST enforce that receipts for a `serial`-tracking SKU include at least one serial number per unit received. Why: without enforcement, serial data silently degrades to quantity-only, destroying the audit trail the milestone exists to provide.
- FR-002: The system MUST enforce that receipts for a `batch`-tracking SKU include a batch code and expiry date. Why: batch tracking without expiry data defeats FEFO allocation.
- FR-003: The system MUST reject duplicate serial numbers within the same tenant and SKU. Why: two units sharing a serial number makes unit-level audit impossible.
- FR-004: The system MUST create one `inventory_unit` row per serialized unit received. Why: the unit row is the durable identity anchor for every subsequent movement, return, and audit query.
- FR-005: The system MUST create or extend a `batch` row on batch receipt and reference the `batch_id` on the ledger entry. Why: the batch row is the durable identity anchor for FEFO ordering and expiry enforcement.
- FR-006: The system MUST transition a serialized unit's `state` column via a ledger-driven service; no controller or command may write the `state` column directly. Why: bypassing the ledger severs the audit trail.
- FR-007: The system MUST validate that a unit's current state permits the requested movement before applying it. Why: a lost unit cannot be sold; a shipped unit cannot be damaged in-warehouse.
- FR-008: The system MUST activate the `picked`, `packaged`, `quality_control`, `returned_pending`, and `backordered` balance fields in the `BalanceProjector`. Why: these fields have been zero since M001; activating them makes balance parity meaningful across all real states.
- FR-009: The system MUST implement FEFO allocation as the default batch selection strategy: pick the batch with the earliest non-null expiry date first, falling back to FIFO (earliest `created_at`) for batches without expiry. Why: selling near-expired stock before newer stock prevents write-offs and is the most common warehouse requirement.
- FR-010: The system MUST reject a pick or sale movement against a batch whose expiry is in the past. Why: selling expired goods creates liability; the system must be a hard stop, not a warning.
- FR-011: The system MUST require a reason code for `mark_damaged` and `mark_lost` movements. Why: `movement.rs` specifies `requires_reason` for these; the balance change is irreversible and operators must justify it.
- FR-012: The system MUST update a unit's `location_id` when a serialized transfer shipment is confirmed, setting it to a sentinel in-transit value or the destination location. Why: the location column drives unit queries; a stale location after shipment would make scan-by-serial return the wrong location.
- FR-013: The system MUST update a unit's `location_id` and `state` when a serialized transfer receipt is confirmed. Why: the unit has physically arrived at its new home.
- FR-014: The system MUST return the unit's full state when scanning by serial number, including whether it is available for sale. Why: the POS operator needs a single API call to confirm a unit is `OnHand` before completing a sale.
- FR-015: The system MUST reject changing a SKU's tracking mode when that SKU has accepted ledger entries. Why: changing mode retroactively would make existing ledger entries uninterpretable.
- FR-016: The system MUST record `unit_id` on ledger entries for serial-tracked movements. Why: the ledger is the source of truth; without `unit_id` the audit trail cannot answer "which physical unit moved?".
- FR-017: The system MUST record `batch_id` on ledger entries for batch-tracked movements. Why: same reasoning as FR-016 for lot-level traceability.
- FR-018: The system MUST paginate and filter unit reads by `sku_code`, `location_code`, `state`, and `serial_number`. Why: warehouse operators query large unit sets during cycle counts.
- FR-019: The system MUST paginate and filter batch reads by `sku_code`, `expiry_before`, `expiry_after`, and `active`. Why: expiry reports and FEFO pre-calculation need filtered batch data.
- FR-020: The system MUST validate all serial and batch movements within the same tenant boundary established by M001. Why: cross-tenant unit visibility would be a data isolation breach.
- FR-021: The system MUST emit an outbox event when a serialized unit changes state, consistent with M005 outbox conventions. Why: downstream systems (POS sync, ERP) need state-change notifications, not just balance-level events.
- FR-022: Migrations introduced in this milestone MUST remain SQLite-portable for test execution. Why: the test suite has run on SQLite since M001; adding Postgres-only features without a guard breaks CI.
- FR-023: The system MUST support `Shipped` and `ReturnedToSupplier` as terminal states; no movement may transition a unit out of a terminal state. Why: terminal states are the permanent record of unit disposition.

## Non-Functional Requirements

- NFR-001: Unit-level state transition rules must be testable without HTTP.
- NFR-002: FEFO batch allocation must be testable without HTTP.
- NFR-003: Balance projection covering all 13 states must be exercisable by the existing replay verification service.
- NFR-004: A scan-by-serial response must return within the same latency envelope as a standard balance read.
- NFR-005: No new frontend dependencies may be introduced by this milestone.
- NFR-006: Serial and batch validation errors must use stable machine-readable codes documented in the API contract.
- NFR-007: The implementation must favor Laravel conventions; no new framework-level abstractions may be introduced without spec-level justification.

## Key Entities

- InventoryUnit: one row per physical serialized unit; holds `unit_id`, `tenant_id`, `sku_id`, `location_id`, `state`, `batch_id`, `serial_number`, `expiry`, `purchasing_price`, `received_at`, `shelf_code`.
- Batch: one row per batch lot; holds `batch_id`, `tenant_id`, `sku_id`, `batch_code`, `manufacture_date`, `expiry_date`, `received_qty`, `remaining_qty`.
- StockState: the 13-value enum governing unit lifecycle (`OnHand`, `Committed`, `Reserved`, `Picked`, `Packaged`, `InTransfer`, `QualityControl`, `Damaged`, `Lost`, `ReturnedPendingInspection`, `Backordered`, `Shipped`, `ReturnedToSupplier`).
- UnitMovement: a ledger entry that also carries `unit_id` or `batch_id` in addition to the standard fields from M001.

## State Transition Rules

A unit may only move between states via an accepted ledger movement. The permitted transitions are:

```
Receipt          → QualityControl (if sku.qc_routing = true)
Receipt          → OnHand         (if sku.qc_routing = false)
QcPass           → OnHand         (from QualityControl or ReturnedPendingInspection)
QcFail           → Damaged        (from QualityControl or ReturnedPendingInspection)
Reserve          → Reserved       (from OnHand)
ReleaseReservation → OnHand       (from Reserved)
Commit           → Committed      (from Reserved)
ReleaseCommitment → OnHand        (from Committed)
PickMovement     → Picked         (from OnHand or Committed)
PackMovement     → Packaged       (from Picked)
TransferShipment → InTransfer     (from OnHand or Reserved)
TransferReceipt  → OnHand         (from InTransfer)
SaleShipment     → Shipped        (from Packaged or Committed) — terminal
PosSale          → Shipped        (from OnHand or Reserved)   — terminal
MarkDamaged      → Damaged        (from OnHand or QualityControl)
MarkUndamaged    → OnHand         (from Damaged)
MarkLost         → Lost           (from OnHand or Damaged)
MarkFound        → OnHand         (from Lost)
CustomerReturnReceipt → ReturnedPendingInspection (from Shipped)
SupplierReturnShipment → ReturnedToSupplier (from OnHand or Damaged) — terminal
LossWriteOff     → Lost           (from OnHand)  — permanent
DamageWriteOff   → Damaged        (from OnHand)  — permanent
Rack/Unrack      — no state change, shelf_code update only
```

Attempting a transition not listed above must be rejected with `inventory.invalid_state_transition`, including the `current_state` and `attempted_movement` in the error detail.

## Balance Field Activation

The following fields in `inventory_balances` are activated by this milestone:

| Field | Populated by | Notes |
|---|---|---|
| `on_hand` | Receipt, AdjustIn, QcPass, MarkFound, MarkUndamaged | Already active in M001 |
| `reserved` | Reserve, ReleaseReservation, Commit | M002 activated |
| `committed` | Commit, ReleaseCommitment, SaleShipment | M002 activated |
| `damaged` | DamageWriteOff, MarkDamaged, QcFail | Was always written; now unit-linked |
| `lost` | LossWriteOff, MarkLost | Was always written; now unit-linked |
| `picked` | PickMovement | NEW: activated in M006 |
| `packaged` | PackMovement | NEW: activated in M006 |
| `quality_control` | Receipt (QC route), QcPass, QcFail | NEW: activated in M006 |
| `returned_pending` | CustomerReturnReceipt, QcPass, QcFail | NEW: activated in M006 |
| `backordered` | Backordered, BackorderRelease | NEW: activated in M006 |
| `in_transfer` | TransferShipment, TransferReceipt | M003 activated |

`is_physically_present` governs which states contribute to `on_hand` in the balance: `OnHand`, `Committed`, `Reserved`, `Picked`, `Packaged`, `InTransfer`, `QualityControl`, `Damaged`, `ReturnedPendingInspection`. `Lost`, `Backordered`, `Shipped`, and `ReturnedToSupplier` do not.

`sellable = max(on_hand - reserved - committed - picked - packaged - quality_control - returned_pending - damaged - lost - safety_stock, 0)`

## Edge Cases

- Receiving a serialized SKU without providing any serial numbers.
- Receiving a batch SKU without a batch code.
- Receiving a batch SKU with a batch code but no expiry date (allowed; treated as non-expiring).
- Duplicate serial number for the same tenant and SKU.
- Duplicate serial number across different SKUs (allowed; uniqueness is per tenant+sku).
- Attempting to sell a unit in `Damaged`, `Lost`, `InTransfer`, `QualityControl`, or `Shipped` state.
- Attempting to transfer a unit that is `Reserved` by a different order than the one initiating the transfer.
- QC fail routing a unit that has no corresponding balance `quality_control` count (replayed out of order).
- FEFO allocation when multiple batches share the same expiry date (tie-break by `batch_id` ascending for determinism).
- FEFO allocation when all batches for a SKU have null expiry (fall back to FIFO).
- Mixing batch and non-batch lines in a single receipt (rejected if SKU is batch-tracked).
- Picking from a batch that has expired (rejected; operator must either discard or mark damaged).
- Returning a unit to `OnHand` from `Damaged` via `mark_undamaged` when damaged count would go negative (rejected; `inventory.negative_balance`).
- Changing a SKU's tracking mode after the first receipt has been recorded.
- Scanning a serial number belonging to a different tenant (returns 404, not 403, to avoid tenant enumeration).
- A transfer receipt arriving for a unit that has been manually marked lost at the source (rejected; unit is not `InTransfer`).

## Assumptions

- QC routing per SKU is a boolean flag (`qc_routing`) on the `skus` table added in this milestone.
- A unit's `batch_id` is immutable after creation; if a batch was incorrectly assigned, a new unit row is created via a correction receipt and the old unit is written off.
- Batch `remaining_qty` is a denormalized counter maintained by the `BalanceProjector` alongside `inventory_balances`; it is not authoritative and can be rebuilt from the ledger.
- The outbox events emitted for unit state changes (FR-021) reuse the M005 `inventory_outbox` table and format.
- For quantity-tracked SKUs, all new movement types (`QcPass`, `QcFail`, `MarkDamaged`, etc.) are valid but operate on aggregate balances only; no `unit_id` is recorded.
- The serialized transfer enforcement in this milestone applies retroactively to M003's optional `serial_number` field: if a transfer item has a `serial_number` set, the corresponding `unit_id` must now be present or the shipment is rejected.

## Dependencies

- PHP 8.3, Laravel 13, Pest 4.
- M001: `stock_ledger_entries`, `inventory_balances`, idempotency, tenant isolation, actor attribution.
- M002: reservation and commitment lifecycle; serialized units must interact with reservation state.
- M003: transfers table and transfer item lines; `serial_number` column on `transfer_items`.
- M005: `inventory_outbox` table for unit state-change events.

## Success Metrics

- All M006 automated tests pass.
- Replay verification reports zero mismatches when all 13 balance fields are populated.
- Scan-by-serial returns correct state for a unit that has passed through QC, been racked, reserved, and committed.
- FEFO allocation test confirms earliest-expiry batch is selected over a newer batch with later expiry.
- No accepted serial or batch write bypasses the ledger service in tests.
- Zero balance fields are permanently zero in a fixture that exercises every movement type.
