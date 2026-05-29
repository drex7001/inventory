# Requirements Checklist: Serial and Batch Tracking

Status: Draft

## Spec Quality

- [ ] No implementation-only detail appears in user story acceptance criteria.
- [ ] Every user story has testable acceptance criteria.
- [ ] Every functional requirement has a stable identifier (FR-001..FR-023).
- [ ] Every non-functional requirement is measurable or reviewable.
- [ ] Out-of-scope items are explicit.
- [ ] Assumptions are documented.
- [ ] Edge cases are documented (including duplicate serial, expired batch, wrong state, terminal state, cross-tenant scan).
- [ ] State transition table is complete and covers all 13 StockState values.
- [ ] Balance field activation table is complete and matches the transition table.

## Domain Completeness

- [ ] Tenant partitioning is present in `inventory_units` and `batches`.
- [ ] Actor attribution is required for every unit movement.
- [ ] Idempotency behavior is specified for serial receipt and unit movements.
- [ ] Terminal states `Shipped` and `ReturnedToSupplier` are enforced and documented.
- [ ] FEFO default allocation strategy is specified with tie-breaking rule.
- [ ] Reason-code requirements for `mark_damaged` and `mark_lost` are specified.
- [ ] Tracking mode lock behavior is specified (no changes after first ledger entry).
- [ ] Balance fields `picked`, `packaged`, `quality_control`, `returned_pending`, `backordered` are activated with correct projection rules.
- [ ] `sellable` derivation is updated to include all newly activated fields.
- [ ] `is_physically_present` mapping is specified for all 13 states.
- [ ] Serialized transfer enforcement (location and state validation) is specified.
- [ ] Returned-pending inspection flow is specified end-to-end.
- [ ] Backorder accounting is specified as a demand field, not a physical state.
- [ ] Outbox event emission is specified for unit state changes.

## API Completeness

- [ ] Headers are specified (unchanged from M001).
- [ ] Error envelope is specified (unchanged from M001).
- [ ] Write endpoints require idempotency keys.
- [ ] Read endpoints define filters and pagination.
- [ ] Status codes are specified.
- [ ] Example payloads are valid JSON.
- [ ] All new error codes are listed in the error code table with HTTP status and meaning.
- [ ] `GET /api/inventory/units/scan` documents 404 behavior as tenant-neutral (no enumeration).
- [ ] Extended `POST /api/inventory/receipts` documents serial and batch payload shapes.
- [ ] Extended `GET /api/inventory/balances` response includes all 13 balance fields.

## Implementation Readiness

- [ ] New schema tables (`batches`, `inventory_units`) and column extensions are listed.
- [ ] New migration list is explicit in `plan.md`.
- [ ] Target Laravel files are listed in `plan.md`.
- [ ] Test strategy is listed with test file names.
- [ ] Verification commands are listed.
- [ ] SQLite test compatibility is considered (string state columns, no DB enum types).
- [ ] Deferred areas are listed (Postgres RLS, COGS, barcode printing, cycle count worksheets).
- [ ] Dependency on M001–M005 is documented.
- [ ] Interaction with M002 (reservations of serialized units) is described.
- [ ] Interaction with M003 (serialized transfers, serial_number field enforcement) is described.
- [ ] Interaction with M005 (outbox events for unit state changes) is described.

## Milestone Exit

- [ ] `php artisan test` passes including all M006 tests.
- [ ] `vendor/bin/pint` passes.
- [ ] `npm run build` passes if frontend or build files changed.
- [ ] Full-lifecycle fixture exercises all 13 balance fields; none permanently zero.
- [ ] Replay verification passes for all 13 fields.
- [ ] FEFO allocation test confirms earliest-expiry batch selected first.
- [ ] Serialized transfer test confirms unit location and state transitions on shipment and receipt.
- [ ] Scan-by-serial returns correct state and `available` flag.
- [ ] Duplicate serial rejection is tested and returns `inventory.duplicate_serial`.
- [ ] Expired batch rejection is tested and returns `inventory.batch_expired`.
- [ ] Terminal state enforcement is tested for both `Shipped` and `ReturnedToSupplier`.
- [ ] M007 production hardening and legacy cutover can begin without altering M006 domain rules.
