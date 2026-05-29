# Requirements Checklist: Channel Policies and Availability

Status: Draft

## Spec Quality

- [ ] No implementation-only detail appears in user story acceptance criteria.
- [ ] Every user story has testable acceptance criteria.
- [ ] Every functional requirement has a stable FR-NNN identifier.
- [ ] Every non-functional requirement is measurable or reviewable.
- [ ] Out-of-scope items are explicit (outbox and sync push deferred to M005).
- [ ] Assumptions are documented (M001/M002 gates, M003 advisory, credentials opacity).
- [ ] Edge cases are documented (zero-window policy, hidden mode, primary-less storefront, buffer > available).

## Domain Completeness

- [ ] Tenant partitioning is present in every M004 domain table.
- [ ] All seven `ChannelExposureMode` variants are specified with formulas and reasons.
- [ ] Policy resolution order is fully specified: priority → specificity → null fallback to Sellable.
- [ ] Specificity formula is defined: `(sku set ? 2 : 0) | (group set ? 1 : 0)`.
- [ ] Location resolution order is fully specified: named → default → error.
- [ ] "No silent fallback" rule is explicit with rationale in research.md.
- [ ] Safety stock is admin-set only; ledger/balance projection cannot modify it.
- [ ] `manage_stocks = false` behaviour is specified for both writes (deferred to M005) and reads (still works).
- [ ] `qty = null` for Hidden mode is specified and its meaning for the sync worker is documented.
- [ ] `reason` string is required and non-null for all modes.
- [ ] `active_to` is exclusive upper bound; zero-length windows are rejected.
- [ ] `policy_overlap` error is defined and will be returned on write, not silently at query time.
- [ ] `compute_display_quantity` makes no writes (pure read model).

## API Completeness

- [ ] Headers are specified (same as M001).
- [ ] Error envelope is specified and consistent with M001.
- [ ] All error codes are listed in `contracts/api.md` with HTTP status.
- [ ] Storefront CRUD endpoints are defined with example payloads.
- [ ] Location attach/detach/set-primary endpoints are defined.
- [ ] Policy CRUD endpoints are defined with all seven mode examples represented.
- [ ] Safety-stock upsert endpoint is defined.
- [ ] Display-quantities endpoint is defined with all mode variants shown in examples.
- [ ] Display-quantities `meta.manage_stocks` field is specified.
- [ ] Display-quantities `meta.resolved_at` field is specified.
- [ ] Pagination defaults and cap are specified.
- [ ] Status codes are listed.

## Implementation Readiness

- [ ] Schema tables and indexes are listed in `data-model.md`.
- [ ] `compute_display_quantity` input/output contract is defined in `data-model.md`.
- [ ] Policy resolution algorithm is written out step by step in `data-model.md`.
- [ ] All mode formulas are written in `data-model.md`.
- [ ] Target Laravel files are listed in `plan.md`.
- [ ] Test strategy is listed (unit for pure logic, feature for API, migration via RefreshDatabase).
- [ ] SQLite compatibility concern for partial unique index is documented with mitigation.
- [ ] M003 `incoming` column degradation path is documented.
- [ ] Verification commands are listed.

## Milestone Boundary

- [ ] M001 dependency (balances, available) is stated explicitly.
- [ ] M002 dependency (reserved, committed) is stated explicitly.
- [ ] M003 advisory dependency (incoming) is stated with degradation path.
- [ ] M005 (outbox + sync push) is named as the next milestone.
- [ ] No outbox or sync push is introduced in M004 spec, plan, or tasks.
- [ ] No M001/M002/M003 migrations or models are modified by M004 tasks.

## Milestone Exit

- [ ] `php artisan test` passes including all M001–M004 tests.
- [ ] `vendor/bin/pint` passes.
- [ ] `npm run build` passes if frontend or build files changed.
- [ ] All seven mode formula unit tests pass.
- [ ] Policy resolution unit tests prove priority and specificity ordering.
- [ ] Location resolution unit tests prove no-silent-fallback error.
- [ ] Display-quantities feature tests prove read-only behaviour (zero writes per call).
- [ ] M005 outbox and sync work can start without changing M004 policy, balance, or storefront semantics.
