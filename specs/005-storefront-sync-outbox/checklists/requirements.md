# Requirements Checklist: Storefront Sync Outbox

Status: Draft

## Spec Quality

- [ ] No implementation-only detail appears in user story acceptance criteria.
- [ ] Every user story has testable acceptance criteria.
- [ ] Every functional requirement has a stable identifier (FR-001..FR-025).
- [ ] Every non-functional requirement is measurable or reviewable.
- [ ] Out-of-scope items are explicit in `milestone.md`.
- [ ] Assumptions are documented in `spec.md`.
- [ ] Edge cases are documented in `spec.md`.
- [ ] Every FR carries a one-line `Why:` explanation.

## Domain Completeness

- [ ] Transactional emit is specified (same transaction as ledger write).
- [ ] `affects_storefront_qty()` gate is specified for each movement type.
- [ ] `manage_stocks = false` skip is specified.
- [ ] Hidden policy skip is specified.
- [ ] `compute_display_quantity` is called at emit time to determine payload quantity.
- [ ] `chk_outbox_payload` constraint (delta XOR absolute_qty) is specified.
- [ ] `request_id` channel-side idempotency is specified.
- [ ] Lease mechanism (`locked_by`, `locked_until`) is specified.
- [ ] Status transitions are enumerated and documented.
- [ ] Dead-letter threshold and manual retry are specified.
- [ ] Absolute-qty supersede of delta rows is specified.
- [ ] Ordering guarantee per `(storefront_id, sku_id)` is specified.
- [ ] Reconciliation emit type (absolute_qty) and repair rationale are specified.
- [ ] `outbox_responses` are required for every dispatch attempt.
- [ ] Reserve and Commit movement emit rationale is documented.
- [ ] Duplicate emit (idempotency replay) is specified as an edge case.
- [ ] Out-of-order delivery is specified as an edge case.
- [ ] Poison row (4xx non-429) path to dead-letter is specified.

## SQLite Portability

- [ ] Claim query uses portable `locked_until IS NULL OR locked_until < ?` predicate.
- [ ] `FOR UPDATE SKIP LOCKED` is documented as an M007 production upgrade, not used in tests.
- [ ] Partial index on `inventory_outbox` is documented as Postgres-specific.
- [ ] Fake clock strategy for `available_after` and `locked_until` tests is documented.
- [ ] `FakeChannelAdapter` is specified so no test makes real HTTP calls.

## API Completeness

- [ ] All four M005 endpoints are specified with full request/response examples.
- [ ] Error envelope matches M001 format.
- [ ] HTTP status codes are specified for all success and error paths.
- [ ] Retry idempotency contract (stable `request_id`) is documented.
- [ ] `409` behavior for non-dead retry is specified.
- [ ] `422` behavior for `manage_stocks=false` reconcile is specified.
- [ ] Pagination is specified for the outbox list endpoint.
- [ ] Response includes nested `responses` array on the detail endpoint.

## Implementation Readiness

- [ ] All four new schema tables and their indexes are listed in `data-model.md`.
- [ ] Status transition state machine is documented in `data-model.md`.
- [ ] Target Laravel file paths are listed in `plan.md`.
- [ ] Channel adapter interface is specified with all methods.
- [ ] Concrete adapter skeletons are listed (Shopify, Daraz, WooCommerce, Manual, POS, Fake).
- [ ] `OutboxEmitter`, `OutboxClaimer`, `OutboxDispatcher`, `ReconciliationService` are specified.
- [ ] Artisan commands (`OutboxDrain`, `OutboxReconcile`) are specified.
- [ ] Laravel scheduler integration is documented in `quickstart.md`.
- [ ] `config/inventory.php` keys for outbox settings are listed in `tasks.md`.
- [ ] Test strategy covers emit gate, drain, backoff, dead-letter, supersede, reconcile, and API.
- [ ] Deferred areas are listed in `data-model.md`.

## Milestone Exit

- [ ] `php artisan test` passes on SQLite with all M005 tests.
- [ ] `vendor/bin/pint` passes.
- [ ] `npm run build` passes if frontend or Vite config changed.
- [ ] Every qualifying ledger write produces correct outbox row count in tests.
- [ ] Dead-letter and retry tests pass with `FakeChannelAdapter`.
- [ ] Reconciliation detects divergence and emits Set repair rows in tests.
- [ ] No test makes a real HTTP call.
- [ ] M006 serial and batch tracking work can start without changing M005 outbox emit semantics.
