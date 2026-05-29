# Feature Specification: Storefront Sync Outbox

Feature: Storefront Sync Outbox
Status: Draft
Created: 2026-05-29
Milestone: 005

## Overview

Every accepted ledger write that changes a storefront-visible quantity must drive an outbound sync to each channel that manages its own stock display. This feature specifies the full lifecycle: emit inside the ledger transaction, drain and dispatch through a channel adapter, record responses, retry on transient failure, dead-letter on exhaustion, and periodically reconcile against channel-reported quantities to self-heal drift.

The feature is API-first. No Blade admin UI is required for this milestone.

## Why this milestone

M001 proved that inventory truth is deterministic and rebuildable. M004 proved that displayed quantities can be computed correctly per storefront policy. Neither milestone delivers the outbound sync path that connects those truths to the external channels that actually display stock to customers. Without this milestone, the correct internal inventory state has no effect on the Shopify, Daraz, or WooCommerce listings operators depend on. The transactional outbox replaces a legacy mechanism that was structurally incapable of guaranteeing delivery (see `research.md` for the full failure analysis).

## Dependencies

- M001: ledger write is the emit point and the source of truth for on_hand.
- M004: `compute_display_quantity` and `DisplayQuantity` are stable before this milestone starts. Storefronts and channel inventory policies are already migrated.

## Users

- Inventory lead: monitors outbox health, inspects dead-lettered rows, and triggers reconciliation.
- Channel integration operator: configures storefront credentials and manages per-channel policy.
- Drain worker process: claims outbox rows and dispatches them to channel adapters.
- Reconciliation scheduler: detects and repairs channel drift on a schedule.
- Integrating service: reads outbox status through authenticated API endpoints.

## User Stories

### US1: Emit Outbox Row on Ledger Write

As the inventory system, I need every qualifying ledger write to emit one outbox row per affected storefront inside the same transaction so a channel crash between the write and the sync never loses an update.

Acceptance criteria:

- Given a committed ledger entry where `movement_type.affects_storefront_qty()` is true, the system creates one outbox row per storefront whose policy mode for the affected SKU is not Hidden and whose `manage_stocks` is true.
- Given the same conditions, the outbox row is written in the same database transaction as the ledger entry.
- Given a ledger entry where `movement_type.affects_storefront_qty()` is false, no outbox rows are emitted.
- Given a storefront whose policy for the SKU resolves to Hidden, no outbox row is emitted for that storefront.
- Given a storefront whose `manage_stocks` is false, no outbox row is emitted for that storefront.
- Given a duplicate ledger write replayed with the same idempotency key, no additional outbox rows are emitted.

### US2: Drain and Dispatch Outbox Rows

As the drain worker, I need to claim pending outbox rows, call the channel adapter, and record the response so each channel receives accurate stock updates.

Acceptance criteria:

- Given a pending outbox row past its `available_after` timestamp, the worker claims it with a lease and dispatches it.
- Given a successful channel response, the row status advances to `sent` and a response row is written.
- Given a 429 or 5xx channel response, the row is rescheduled with exponential backoff and a response row is written recording the failure.
- Given a row that has reached the maximum attempt count, its status is set to `dead` and it is not retried further.
- Given two rows for the same `(storefront, sku)`, the worker processes them in `created_at` order to preserve delivery ordering per channel/SKU pair.
- Given a worker crash mid-dispatch, the lease expires and another worker instance can claim the row.

### US3: Absolute-Qty Repair

As the drain worker, I need to prefer absolute-qty (Set) rows over accumulated delta rows for the same `(storefront, sku)` so quantity drift caused by out-of-order or failed delta deliveries self-heals.

Acceptance criteria:

- Given a pending `absolute_qty` row and an older pending `delta` row for the same `(storefront, sku)`, the worker sends the Set operation and marks the superseded delta rows as `superseded` without dispatching them.
- Given a Set row dispatched successfully, subsequent delta rows accumulate from that new baseline.
- Given only delta rows for a `(storefront, sku)`, the worker processes them in order.

### US4: Reconciliation

As the inventory lead, I need a reconciliation job that compares our computed display quantity against the channel-reported quantity and emits a Set repair row when they diverge so drift is corrected automatically.

Acceptance criteria:

- Given a storefront whose channel-reported quantity for a SKU differs from `compute_display_quantity`, the reconciliation job emits an `absolute_qty` outbox row with a fresh `request_id`.
- Given a storefront that matches exactly, the reconciliation job records a match line and emits no outbox row.
- Given a storefront with `manage_stocks = false`, the reconciliation job skips that storefront.
- Given a reconciliation run, the job stores a header record and row-level results durable for operator inspection.

### US5: Inspect Outbox and Retry

As the inventory lead, I need API endpoints to list outbox rows, read their channel responses, and manually retry dead-lettered rows so I can diagnose and recover from sync failures.

Acceptance criteria:

- Given a GET request with filters, the API returns paginated outbox rows.
- Given a row id, the API returns the row detail including all outbox response records.
- Given a POST retry request on a dead-lettered row, the system resets the row to pending with `attempts = 0` and a refreshed `available_after` so the worker picks it up.
- Given a POST retry on a row with status other than `dead`, the system rejects the request.

## Functional Requirements

- FR-001: The system MUST emit one outbox row per qualifying storefront inside the same database transaction as the accepted ledger write.
  Why: a separate insert after the transaction commits creates the dual-write window that caused the legacy polling loop to lose updates.
- FR-002: A storefront qualifies for outbox emit only if `movement_type.affects_storefront_qty()` returns true for the ledger entry's movement type.
  Why: internal state transitions that do not change display quantity (Rack, Unrack, QcPass, QcFail, MarkUndamaged, MarkFound) must not generate unnecessary channel API calls.
- FR-003: A storefront qualifies for outbox emit only if `manage_stocks` is true.
  Why: read-only storefronts are not configured to accept inventory pushes; emitting rows for them would cause rejected API calls.
- FR-004: A storefront qualifies for outbox emit only if `compute_display_quantity` resolves to a mode that is not Hidden for the affected SKU.
  Why: Hidden means the operator has explicitly opted out of syncing that SKU to that storefront; silently skipping it avoids unnecessary channel calls.
- FR-005: The outbox row MUST store exactly one of `delta` (signed integer) or `absolute_qty` (non-null integer), not both.
  Why: the channel adapter must know whether to call Adjust or Set without ambiguity.
- FR-006: The outbox row MUST store a `request_id` (UUID) used as the channel-side idempotency key.
  Why: channels like Shopify accept a request identifier that prevents double-application of the same adjustment if the adapter retries after a network timeout.
- FR-007: The outbox row MUST store `correlation_id` and `ledger_entry_id` for traceability.
  Why: operators must be able to trace a channel update back to the exact ledger entry and business transaction that caused it.
- FR-008: The worker MUST claim rows using a lease (`locked_by` + `locked_until`) rather than deleting them at claim time.
  Why: lease-based claiming allows recovery if the worker crashes; the row remains claimable after the lease expires.
- FR-009: The worker MUST process rows for a given `(storefront_id, sku_id)` in `created_at` order.
  Why: out-of-order delivery would leave the channel with a stale quantity after a retry sequence.
- FR-010: The worker MUST write an `outbox_response` row after every dispatch attempt, including failed ones.
  Why: response history is required for operator diagnosis and audit; a missing response row means the attempt is unaccountable.
- FR-011: The worker MUST apply exponential backoff by advancing `available_after` on each failed attempt.
  Why: immediate retry on a rate-limited or degraded channel amplifies load and burns the attempt budget.
- FR-012: The worker MUST set status to `dead` when `attempts` reaches the configured ceiling.
  Why: dead-lettering stops the retry loop and surfaces the row for operator action instead of silently exhausting resources.
- FR-013: A `dead` row MUST be retryable via a manual API action that resets status to `pending` and `attempts` to 0.
  Why: operators need a recovery path that does not require direct database access.
- FR-014: Given a pending `absolute_qty` row for `(storefront_id, sku_id)`, the worker MUST supersede any older pending `delta` rows for the same pair before dispatching the Set operation.
  Why: sending accumulated deltas after a Set would undo the repair.
- FR-015: Reconciliation MUST pull the channel-reported quantity via the adapter's `pull_product_inventory` method.
  Why: using the channel's own reported value is the only way to detect drift caused by actions outside this system.
- FR-016: Reconciliation MUST emit an `absolute_qty` outbox row (not a delta) when it detects divergence.
  Why: a Set repair is idempotent and self-describing; a delta repair requires knowing the current channel state, which introduces another race.
- FR-017: A reconciliation run MUST store a header record and row-level results durable after the run.
  Why: aligns with the M001 parity ethos — every verification run is inspectable.
- FR-018: The worker logic (claim, dispatch decision, backoff calculation, dead-letter gate) MUST be exercisable on SQLite.
  Why: the test suite runs on SQLite; `FOR UPDATE SKIP LOCKED` is a Postgres optimisation documented for M007.
- FR-019: `FOR UPDATE SKIP LOCKED` MUST be documented as a production hardening item for M007 and MUST NOT be assumed in the SQLite test suite.
  Why: SQLite does not support `SKIP LOCKED`; silently using it would break CI.
- FR-020: Channel credentials MUST be stored as opaque JSON per storefront and never logged.
  Why: credentials are secrets; logging them or leaking them in error messages is a security failure.
- FR-021: The outbox emit step MUST call `compute_display_quantity` to determine the payload quantity for each qualifying storefront.
  Why: the quantity pushed to the channel must reflect the display policy, not raw on_hand.
- FR-022: Reserve and Commit movement types MUST trigger outbox emit because they change `available` (and therefore the display quantity) even though they do not change `on_hand`.
  Why: `affects_storefront_qty()` returns true for Reserve and Commit; a customer browsing a Shopify store should see the reduced available count immediately.
- FR-023: API reads on outbox rows MUST be paginated and bounded.
  Why: the outbox table will accumulate a high row volume in production.
- FR-024: All domain timestamps MUST be stored in UTC.
  Why: consistent with M001 NFR-004.
- FR-025: Migrations MUST run against SQLite for test execution.
  Why: consistent with M001 FR-029.

## Non-Functional Requirements

- NFR-001: The outbox emit path MUST add negligible latency to the ledger write transaction (no network calls inside the transaction).
  The transaction writes a database row; the channel API call happens asynchronously in the drain worker.
- NFR-002: The drain worker MUST be restartable without reprocessing already-sent rows.
  Status transitions are the restart guard; `sent` rows are never claimed again.
- NFR-003: The adapter interface MUST be injectable for testing so unit tests never make real HTTP calls.
- NFR-004: Worker claim logic MUST be testable with a fake clock to exercise `available_after` and `locked_until` expiry without wall-clock sleeps.
- NFR-005: The reconciliation job MUST be schedulable via the Laravel task scheduler and also triggerable on demand via API.
- NFR-006: Dead-lettered rows MUST surface in the outbox list API with their `last_error` and full response history.
- NFR-007: The implementation SHOULD favor Laravel conventions (commands, queues, scheduled tasks) over custom framework code.
- NFR-008: Channel adapter implementations MUST be skeletons that compile and satisfy the interface; real channel GraphQL or REST wiring is implementation detail and does not block milestone completion.

## Key Entities

- Outbox row: a pending sync event linking a ledger entry to a storefront and a computed quantity payload.
- Outbox response: the recorded result of one dispatch attempt, including channel document id, HTTP status, and body.
- Channel adapter: the component that translates an outbox payload into a channel API call (Adjust or Set).
- Reconciliation run: a comparison of computed display quantities against channel-reported quantities, producing a header and row-level results.
- DisplayQuantity: the pure output of `compute_display_quantity` (from M004) — qty, mode_used, policy_applied, reason.

## Edge Cases

- Duplicate emit: a ledger entry that is replayed via its idempotency key must not produce a second outbox row.
- Duplicate outbox row delivery: if the worker sends a row and then crashes before advancing its status, the next worker picks it up again and sends it again; the `request_id` on the channel call provides channel-side idempotency.
- Channel 429 response: backoff and reschedule; do not count as a fatal failure until attempts are exhausted.
- Channel 5xx response: same as 429 — backoff.
- Poison row: a row that the adapter consistently rejects with 4xx (not 429) should advance to `dead` rather than retrying indefinitely. The attempt ceiling applies.
- Out-of-order delivery: given that `created_at` ordering is enforced per `(storefront_id, sku_id)`, a row cannot be dispatched ahead of an older pending row for the same pair.
- Set superseding pending deltas: when a reconciliation or repair emits an `absolute_qty` row, older pending `delta` rows for the same pair must be marked `superseded` before the Set is dispatched.
- SKU on multiple storefronts: each storefront gets its own outbox row; processing for one storefront does not affect another.
- `manage_stocks = false`: no outbox row emitted, no channel call attempted.
- Hidden policy: no outbox row emitted even if `manage_stocks = true`.
- Reserve/Commit movements: `affects_storefront_qty()` is true; outbox row must be emitted with the new `available` quantity as the payload.
- No active policy: fall back to `Sellable` mode (the tenant default) as `compute_display_quantity` specifies.
- Empty storefronts: if a tenant has no storefronts, the emit loop produces zero rows without error.
- Adapter returns `NotConfigured`: treat as a configuration failure, advance to `dead` immediately without counting toward the retry budget.

## Assumptions

- M004 storefronts and channel inventory policies are migrated and stable before implementation starts.
- M001 `LedgerWriter` is the only code path that writes accepted ledger entries.
- `compute_display_quantity` is a pure function callable inside a database transaction without network I/O.
- Each storefront has at most one credential set. Multi-credential rotation is deferred.
- The test environment uses SQLite in memory; Postgres-specific features are documented but not required for test passage.
- A default drain interval and retry ceiling can be configured via `config/inventory.php` and env vars.

## Dependencies

- PHP 8.3.
- Laravel 13.
- Pest 4 with Laravel plugin.
- M001: ledger write path, idempotency, tenant foundation.
- M004: `compute_display_quantity`, storefronts, channel inventory policies, `DisplayQuantity`.

## Success Metrics

- All M005 automated tests pass on SQLite.
- Every qualifying ledger write produces the correct number of outbox rows in tests.
- Dead-letter and retry behaviors are covered by tests with a fake adapter.
- Reconciliation detects drift and emits Set repair rows in tests.
- No channel adapter makes a real HTTP call in tests.
- Operators can trace any outbox row back to its originating ledger entry through the API.
