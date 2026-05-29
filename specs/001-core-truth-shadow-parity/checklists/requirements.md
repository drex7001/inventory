# Requirements Checklist: Core Truth + Shadow Parity

Status: Draft

## Spec Quality

- [ ] No implementation-only detail appears in user story acceptance criteria.
- [ ] Every user story has testable acceptance criteria.
- [ ] Every functional requirement has a stable identifier.
- [ ] Every non-functional requirement is measurable or reviewable.
- [ ] Out-of-scope items are explicit.
- [ ] Assumptions are documented.
- [ ] Edge cases are documented.

## Domain Completeness

- [ ] Tenant partitioning is present in every domain table.
- [ ] Actor attribution is required for every stock write.
- [ ] Idempotency behavior is specified for replay and conflict.
- [ ] Negative on-hand rejection is specified.
- [ ] Ledger immutability is specified.
- [ ] Balance projection and replay are specified.
- [ ] Snapshot parity is read-only against current stock state.

## API Completeness

- [ ] Headers are specified.
- [ ] Error envelope is specified.
- [ ] Write endpoints require idempotency keys.
- [ ] Read endpoints define filters and pagination.
- [ ] Status codes are specified.
- [ ] Example payloads are valid JSON.

## Implementation Readiness

- [ ] Schema tables and indexes are listed.
- [ ] Target Laravel files are listed.
- [ ] Test strategy is listed.
- [ ] Verification commands are listed.
- [ ] SQLite test compatibility is considered.
- [ ] Deferred areas are listed.

## Milestone Exit

- [ ] `php artisan test` passes.
- [ ] `vendor/bin/pint` passes.
- [ ] `npm run build` passes if frontend or build files changed.
- [ ] Replay verification passes for normal fixtures.
- [ ] Parity verification produces durable report rows.
- [ ] M2 reservations and checkout work can start without changing M1 ledger semantics.
