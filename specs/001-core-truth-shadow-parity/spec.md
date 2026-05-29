# Feature Specification: Core Truth + Shadow Parity

Feature: Core Truth + Shadow Parity
Status: Draft
Created: 2026-05-29
Milestone: 001

## Overview

Create the first production-shaped Laravel inventory capability. The service records stock changes in an immutable ledger, maintains rebuildable current balances, exposes balance and audit reads, and verifies shadow parity against imported legacy stock data.

The feature is API-first. A Blade admin UI is not required for this milestone.

## Users

- Inventory lead: imports opening stock, corrects stock, and reviews drift.
- Warehouse operator: records receipts and adjustments through an internal tool or API client.
- Integrating service: reads balances and ledger history through authenticated internal APIs.
- Engineer/operator: runs replay and parity verification during shadow mode.

## User Stories

### US1: Import Opening Balances

As an inventory lead, I need to import opening balances from legacy stock data so the new inventory service starts from a known baseline.

Acceptance criteria:

- Given a tenant, SKU, location, quantity, source document, and idempotency key, the system creates one opening balance ledger entry.
- Given duplicate import rows for the same idempotency key, the system returns the original ledger entry instead of creating a duplicate.
- Given unknown SKU or location references, the system rejects or records the row as failed without changing balances.
- Given a successful import, the current balance equals the imported quantity.

### US2: Record Stock Movements

As a warehouse operator, I need to record receipts and manual adjustments so stock changes are auditable and reflected in balances.

Acceptance criteria:

- Given a receipt movement, the ledger stores a positive quantity delta and the balance increases.
- Given an adjustment out, the system rejects the write if it would make on-hand stock negative.
- Given a correction, the system stores a new ledger entry rather than mutating previous entries.
- Given a reason code requirement for adjustments, missing reason codes are rejected.

### US3: Read Current Availability

As an integrating service, I need to read current stock by SKU and location so downstream systems can display accurate availability.

Acceptance criteria:

- Balance reads can filter by tenant, SKU code, location code, and active status.
- Each balance response includes `on_hand`, `reserved`, `committed`, `damaged`, `lost`, `safety_stock`, and `sellable`.
- `sellable` is derived from current balance fields and is never negative.
- Missing balances return zero quantities only when the SKU and location are valid.

### US4: Audit Stock History

As an inventory lead, I need to inspect stock movement history so I can explain how a balance was reached.

Acceptance criteria:

- Ledger reads can filter by SKU, location, movement type, source document, actor, and date range.
- Ledger entries include actor, reason code, idempotency key, correlation id, source document, quantity delta, and resulting on-hand quantity.
- Ledger entries are append-only through application services.

### US5: Verify Shadow Parity

As an engineer/operator, I need to compare new inventory balances with legacy stock snapshots so we can decide when the new service is safe to rely on.

Acceptance criteria:

- A legacy snapshot can be imported without changing current balances.
- A parity run compares snapshot rows against current balances and stores drift lines.
- Drift lines show SKU, location, legacy quantity, new quantity, delta, and classification.
- A replay verification can rebuild balances from ledger entries and report mismatches.

## Functional Requirements

- FR-001: The system MUST support tenants as a first-class partition key on every inventory table.
- FR-002: The system MUST support SKUs with at least `quantity`, `serial`, and `batch` tracking types, but M1 behavior only needs quantity-tracked stock.
- FR-003: The system MUST support locations with warehouse, store, and virtual types.
- FR-004: The system MUST store stock writes as immutable ledger entries.
- FR-005: The system MUST store signed integer quantity deltas on ledger entries.
- FR-006: The system MUST reject stock writes that would make `on_hand` negative.
- FR-007: The system MUST maintain a current `inventory_balances` projection inside the same database transaction as the accepted ledger write.
- FR-008: The system MUST calculate `sellable` as a pure function of balance fields.
- FR-009: The system MUST require an idempotency key for every stock write.
- FR-010: The system MUST enforce uniqueness of idempotency keys within a tenant.
- FR-011: Retrying the same write with the same idempotency key MUST return the original result.
- FR-012: Reusing an idempotency key with a different payload MUST be rejected as a conflict.
- FR-013: Adjustment movements MUST require a reason code.
- FR-014: Every stock write MUST record an actor.
- FR-015: Every stock write MUST record a source type and source id when available.
- FR-016: Ledger entries MUST include resulting on-hand quantity after the movement.
- FR-017: Previous ledger entries MUST NOT be edited or deleted by application code.
- FR-018: Opening balance import MUST produce ledger entries, not direct balance mutations.
- FR-019: Legacy snapshot import MUST not mutate current inventory balances.
- FR-020: Parity verification MUST store a report header and row-level drift lines.
- FR-021: Replay verification MUST recompute balances from ledger entries and compare them with stored balances.
- FR-022: API requests MUST include a tenant identifier.
- FR-023: Internal API requests MUST authenticate with a configured API key for M1.
- FR-024: API errors MUST use consistent JSON responses with machine-readable codes.
- FR-025: Balance reads MUST be paginated or bounded.
- FR-026: Ledger reads MUST be paginated or bounded.
- FR-027: All domain timestamps MUST be stored in UTC.
- FR-028: Database-backed tests MUST use `RefreshDatabase`.
- FR-029: Migrations MUST run against SQLite for test execution.
- FR-030: Production-specific database optimizations MUST be deferred unless they can be guarded without breaking SQLite tests.

## Non-Functional Requirements

- NFR-001: Domain behavior must be testable without HTTP.
- NFR-002: Controllers must delegate business rules to services or actions.
- NFR-003: The first implementation must avoid new frontend dependencies.
- NFR-004: The first implementation must not require a queue worker for correctness.
- NFR-005: Drift reports must be durable and inspectable after the verification run.
- NFR-006: The API must be explicit about conflicts, validation errors, and not-found references.
- NFR-007: The implementation should favor Laravel conventions over custom framework code.

## Key Entities

- Tenant: business partition for all inventory data.
- Actor: user, system, integration, or migration process responsible for a stock write.
- SKU: sellable or tracked product unit.
- Location: warehouse, store, or virtual stock bucket.
- Stock ledger entry: immutable stock movement event.
- Inventory balance: current projected stock state per tenant, SKU, and location.
- Legacy snapshot: imported reference data from the legacy stock system.
- Drift report: result of comparing current balances with a legacy snapshot.

## Edge Cases

- Duplicate idempotency key with identical payload.
- Duplicate idempotency key with different payload.
- Negative quantity in an opening balance import.
- Zero quantity movement.
- Adjustment out greater than on-hand quantity.
- Unknown SKU code during legacy import.
- Unknown location code during legacy import.
- Multiple opening balance imports for the same SKU/location.
- Empty legacy snapshot.
- Snapshot row exists for a SKU/location with no current balance.
- Current balance exists for a SKU/location missing from the legacy snapshot.
- Replay mismatch caused by direct database edits.

## Assumptions

- The repo remains a Laravel 13 application for this milestone.
- M1 uses internal API key authentication instead of full user auth scaffolding.
- A default tenant can be seeded for local development and tests.
- Legacy parity input can be represented as imported snapshot rows, even if the direct legacy MySQL connector is implemented later.
- Serial and batch tracking are modeled now but enforced in later milestones.

## Dependencies

- PHP 8.3.
- Laravel 13.
- Pest 4 with Laravel plugin.
- Existing Node/Vite/Tailwind toolchain only if frontend files are touched.

## Success Metrics

- All M1 automated tests pass.
- Replay verification reports zero mismatches for normal test fixtures.
- Legacy parity reports zero drift for matching fixtures and deterministic drift for mismatched fixtures.
- No accepted stock write bypasses the ledger service in tests.
- Operators can explain a balance using only ledger history.
