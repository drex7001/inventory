# Requirements Checklist: Production Hardening + Cutover

Status: Draft

## Spec Quality

- [ ] No implementation-only detail appears in user story acceptance criteria.
- [ ] Every user story has testable acceptance criteria.
- [ ] Every functional requirement has a stable identifier (FR-001..FR-025).
- [ ] Every non-functional requirement is measurable or reviewable (NFR-001..NFR-010).
- [ ] Out-of-scope items are explicit in `milestone.md`.
- [ ] Assumptions are documented in `spec.md`.
- [ ] Edge cases are documented in `spec.md`.

## Domain Completeness

- [ ] RLS enablement covers every domain table from M001–M006 and M007.
- [ ] The advisory lock hot path covers reservation, commit, and sale writes.
- [ ] FOR UPDATE SKIP LOCKED is specified for the outbox drain.
- [ ] Per-tenant API keys include scopes, revocation, prefix, and hashed secret.
- [ ] Grace period migration from M001 shared key is specified.
- [ ] Cutover state machine covers all three phases: shadow, dual_write, primary.
- [ ] The seven-day gate is specified for both shadow → dual_write and
       dual_write → primary.
- [ ] Rollback from dual_write to shadow is specified with no data loss.
- [ ] Live legacy connector is read-only with graceful unavailability handling.
- [ ] Dual-write strategy (new service first) is documented with rationale.
- [ ] Per-tenant and per-SKU phasing is specified.
- [ ] All M001 open questions have recommended answers in `research.md`.
- [ ] Items flagged NEEDS HUMAN DECISION are identified.

## Portability Completeness

- [ ] Every Postgres-specific migration has a documented driver guard strategy.
- [ ] SQLite suite is expected to pass after Postgres-only migrations are added.
- [ ] `@group postgres` annotation strategy is documented in `plan.md`.
- [ ] Postgres CI lane is documented in `plan.md`.
- [ ] `AdvisoryLockService` has a SQLite no-op path.
- [ ] Outbox drain `FOR UPDATE SKIP LOCKED` has a SQLite fallback.

## API Completeness

- [ ] All M007 endpoints are listed in `contracts/api.md`.
- [ ] Each endpoint specifies its required scope.
- [ ] Health endpoints are specified as unauthenticated.
- [ ] Error codes for all M007 domain errors are listed.
- [ ] Grace period behavior is specified.
- [ ] Response envelopes match M001 format.
- [ ] HTTP status codes are specified (including 202, 403, 503).
- [ ] `raw_key` return policy (once-only) is documented.

## Implementation Readiness

- [ ] Schema tables, indexes, and Postgres objects are listed in `data-model.md`.
- [ ] New and modified Laravel files are listed in `plan.md`.
- [ ] Test strategy is listed in `plan.md`.
- [ ] Verification commands are listed in `plan.md`.
- [ ] SQLite and Postgres CI test strategies are both documented.
- [ ] Deferred areas (legacy decommission) are listed in `milestone.md`.
- [ ] M007 task list covers all implementation work.

## Cutover Readiness

- [ ] Shadow gate entry criterion is specified (from M001: seven consecutive
       business days of zero unexplained drift).
- [ ] Dual-write gate criterion is specified (seven additional consecutive
       business days in dual_write phase).
- [ ] Stop-legacy-writes criterion is specified.
- [ ] Rollback plan is specified (dual_write → shadow).
- [ ] Primary-phase rollback path (manual ops procedure) is documented as out
       of scope for the rollback endpoint.
- [ ] Per-tenant and per-SKU phasing is implementable from the data model.
- [ ] `cutover_events` immutability is enforced.
- [ ] Production cutover runbook is listed as a task (T069).

## Milestone Exit

- [ ] `php artisan test --exclude-group postgres` passes (SQLite suite).
- [ ] `php artisan test --group postgres` passes (Postgres CI lane).
- [ ] `vendor/bin/pint` passes.
- [ ] `npm run build` passes if frontend or build files changed.
- [ ] RLS blocks cross-tenant reads in the Postgres test.
- [ ] Advisory lock integration test passes.
- [ ] Per-tenant API key auth works end-to-end.
- [ ] Live legacy connector produces drift reports in staging.
- [ ] At least one tenant has completed shadow → dual_write → primary in staging.
- [ ] All M001–M006 regression tests pass without modification.
- [ ] All M001 open questions are answered (or flagged for human decision).
- [ ] Production cutover runbook is complete and reviewed.
- [ ] Post-cutover operations boundary is documented in `milestone.md`.
