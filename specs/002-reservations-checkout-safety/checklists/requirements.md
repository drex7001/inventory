# Requirements Checklist: Reservations + Checkout Safety

Status: Draft
Milestone: 002

## Spec Quality

- [ ] No implementation-only detail appears in user story acceptance criteria.
- [ ] Every user story has testable acceptance criteria.
- [ ] Every functional requirement has a stable identifier.
- [ ] Every functional requirement has a `Why:` rationale note.
- [ ] Every non-functional requirement is measurable or reviewable.
- [ ] Out-of-scope items are explicit.
- [ ] Assumptions are documented.
- [ ] Edge cases are documented.
- [ ] The "Why this milestone" rationale is present in spec.md.
- [ ] Milestone dependency on M001 is stated in milestone.md, spec.md, plan.md, and data-model.md.
- [ ] The next milestone (003 Transfers) is named in milestone.md.

## Domain Completeness

- [ ] Reservation lifecycle states (pending, committed, released, expired) are defined.
- [ ] Reservation source kinds (cart, pos, order_hold, transfer_hold) are defined.
- [ ] `is_expired` predicate is defined in terms of `expires_at` and `now()`, not the state flag.
- [ ] All six new movement types are listed with exact projection semantics.
- [ ] `available` formula is stated: `on_hand - committed - reserved - safety_stock - damaged - quality_control`.
- [ ] Negative-balance rejection applies to all new movement types.
- [ ] Idempotency behavior for reservation creation is specified (replay and conflict).
- [ ] Reaper correctness guarantee is stated: expiry check is independent of reaper timeliness.
- [ ] Concurrency control (lockForUpdate on balance row) is specified for all write paths.
- [ ] POS quick-sale flow is specified separately from cart-commit flow.
- [ ] Actor attribution is required for every new ledger entry.
- [ ] Reaper relaxes M001 NFR-004 with a documented rationale.

## API Completeness

- [ ] All new endpoints are listed in contracts/api.md.
- [ ] Error codes are defined with HTTP status for each.
- [ ] Request and response examples are valid JSON.
- [ ] Idempotency-Key requirement is stated for write endpoints.
- [ ] Read endpoints define filters and pagination.
- [ ] Balance response `available` field is included.
- [ ] Commit and release endpoints do not require Idempotency-Key (naturally idempotent by state machine).

## Implementation Readiness

- [ ] New table (`reservations`) columns and indexes are listed in data-model.md.
- [ ] SQLite partial index guard is documented.
- [ ] Modified M001 files (MovementType enum, BalanceProjector) are identified; no M001 migration files are changed.
- [ ] Target Laravel files (models, services, commands, controllers, requests, factories) are listed in plan.md.
- [ ] Test strategy covers every acceptance criterion and edge case.
- [ ] Concurrent write test is specified (two simultaneous quick sales for last unit).
- [ ] Verification commands are listed.
- [ ] SQLite test compatibility is considered.
- [ ] Deferred areas are listed (advisory locks → M007, transfers → M003, storefront sync → M004).

## Milestone Exit

- [ ] `php artisan test` passes with all M001 and M002 tests.
- [ ] `vendor/bin/pint` passes.
- [ ] `npm run build` passes if frontend or build files changed.
- [ ] M001 replay verification produces zero mismatches with M002 movements present.
- [ ] Over-reservation is demonstrated impossible: no fixture can produce negative `available` through the service layer.
- [ ] Expired reservation rejection works without reaper having run.
- [ ] Concurrent quick-sale test: exactly one success, one rejection for the last unit.
- [ ] M003 (Transfers) work can start without changing M002 reservation or balance semantics.
