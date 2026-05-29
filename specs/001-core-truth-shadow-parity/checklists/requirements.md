# Requirements Checklist: Core Truth + Shadow Parity

Status: Passed

## Spec Quality

- [X] No implementation-only detail appears in user story acceptance criteria.
- [X] Every user story has testable acceptance criteria.
- [X] Every functional requirement has a stable identifier.
- [X] Every non-functional requirement is measurable or reviewable.
- [X] Out-of-scope items are explicit.
- [X] Assumptions are documented.
- [X] Edge cases are documented.

## Domain Completeness

- [X] Tenant partitioning is present in every domain table.
- [X] Actor attribution is required for every stock write.
- [X] Idempotency behavior is specified for replay and conflict.
- [X] Negative on-hand rejection is specified.
- [X] Ledger immutability is specified.
- [X] Balance projection and replay are specified.
- [X] Snapshot parity is read-only against current stock state.

## API Completeness

- [X] Headers are specified.
- [X] Error envelope is specified.
- [X] Write endpoints require idempotency keys.
- [X] Read endpoints define filters and pagination.
- [X] Status codes are specified.
- [X] Example payloads are valid JSON.

## Implementation Readiness

- [X] Schema tables and indexes are listed.
- [X] Target Laravel files are listed.
- [X] Test strategy is listed.
- [X] Verification commands are listed.
- [X] SQLite test compatibility is considered.
- [X] Deferred areas are listed.

## Milestone Exit

- [X] `php artisan test` passes.
- [X] `vendor/bin/pint` passes.
- [X] `npm run build` passes if frontend or build files changed.
- [X] Replay verification passes for normal fixtures.
- [X] Parity verification produces durable report rows.
- [X] M2 reservations and checkout work can start without changing M1 ledger semantics.
