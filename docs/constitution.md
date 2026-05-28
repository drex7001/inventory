# Constitution — TES Inventory Engine

> **What this document is.** The durable principles every change must respect. Code, schema migrations, API designs, deployment choices — all are checked against these. The constitution evolves slowly; the spec evolves with the product; the code evolves daily.
>
> If a proposed change conflicts with an article here, the change is wrong by default — or the article needs an amendment with a stated reason.

## Article I — The ledger is the only source of truth

Every stock change is one or more INSERTs into the ledger. No UPDATE, no DELETE, ever, on history. The Postgres role used by the service has UPDATE and DELETE revoked at the grant level so even a bug cannot mutate the past.

Balances and other read models are projections. They can be wrong; they can be rebuilt. The ledger cannot be wrong without an act of operator intent (an `admin_role` writing a `MIGRATION_CORRECTION` row, itself logged).

**Why.** The legacy system's pathology is 23 mutator methods on a derived-column table. Reconciliation became a regular operation. This constitution makes drift architecturally impossible.

## Article II — State transitions go through a typed enum

`MovementType` and `StockState` are exhaustive enums in `inventory-core`. Adding a new movement is a one-place change; the compiler then forces every consumer (the projection, the API mapping, the SQL enum migration, the audit views) to handle it.

No string literals encoding movement intent (`'MANUAL_SALE'`, `'LOST'`) anywhere in the codebase. If it isn't in the enum, it doesn't exist.

**Why.** Legacy code shoved meaning into `inventory.po_out_number` as ad-hoc strings. The compiler can't help with strings.

## Article III — Channel exposure is a pure function

`compute_display_quantity(sku, storefront, balances, policies) -> DisplayQuantity` reads only. It never writes to truth tables. It is referentially transparent — same inputs, same output, property-tested as such.

The number shown to customers is a *view* over the truth. Checkout always validates against the truth (`available`), never against the view.

**Why.** Shopify accepting an order for stock the warehouse already moved is the single most common legacy oversell pattern. Separating view from truth closes it by construction.

## Article IV — No oversell, no double-deduct

Every reservation acquires a per-(tenant, sku, location) advisory lock before checking `available`. Every write endpoint accepts an idempotency key; the ledger has a unique index on it. A retried request returns the original response.

If the database tells us the change would produce a negative `available`, we abort the transaction. The Postgres CHECK constraint is the tripwire.

**Why.** Concurrent reservations and slow-double-submit are the bugs we are explicitly designing out, not bugs we hope to never hit.

## Article V — Every movement names its actor and reason

Each ledger row carries `actor_kind` + `actor_id` (user, service, or system) and, where the movement requires it (`AdjustIn`, `AdjustOut`, `LossWriteOff`, `DamageWriteOff`, `MarkLost`, `MarkDamaged`), a `reason_code`. Without the reason, the entry doesn't validate.

Each row also carries a `correlation_id` that ties together every entry produced by one logical operation (e.g. a transfer that produces a shipment + receipt pair).

**Why.** "Who did this and why" is the question reconciliation answers. We want that answer in the row, not reconstructed.

## Article VI — Multi-tenant by default, single-tenant in operation

`tenant_id` is on every domain row, on every API request, in every repository signature. Postgres Row-Level Security is the safety net: a missing `WHERE tenant_id` clause returns zero rows.

TES today is single-tenant; we run with a default tenant. The schema doesn't know that. This costs little and keeps the option open.

**Why.** Retrofitting multi-tenancy is structural debt. Carrying it from day 1 is one column per table.

## Article VII — The legacy app integrates over HTTP only

We do not share a database with the CodeIgniter app. We do not dual-write to legacy tables after cutover. The PHP side talks to the Rust service through one thin adapter (`InventoryService.php`) whose method signatures mirror the legacy ORM methods so call sites barely change.

**Why.** Database-level coupling between the systems would reproduce the very problem we're fixing — two writers, no atomicity. HTTP is a clean boundary.

## Article VIII — Tests prove invariants, not just behaviour

The pure domain (`inventory-core`) is covered by unit tests *and* property tests. The property tests assert invariants directly: ledger sum equals projection, no balance component goes negative, idempotent replay is a no-op, policy resolution is referentially transparent.

The chaos integration test asserts oversell-impossibility under concurrency, not just under happy paths.

Integration tests use real Postgres via testcontainers. No DB mocks.

**Why.** The legacy system passed all the unit tests it had. Property tests over invariants are the strongest defence we have against the same outcome.

## Article IX — Observability is part of the feature, not bolt-on

Every ledger entry, reservation, outbox dispatch, and channel response is traceable end-to-end via `correlation_id`. Logs are structured JSON. Metrics expose `ledger_entries_total{movement_type}`, `reservations_active`, `outbox_lag_seconds`, `outbox_dead_letters_total{storefront,reason}`.

A production incident has to be diagnosable from these without re-running anything.

**Why.** Inventory mistakes have business cost (oversells, refunds, lost trust). When they happen we need to see *what* happened, not guess.

## Article X — Cutover is shadow-mode-then-switch

Until M2 cutover, the PHP app keeps its existing writes AND calls the Rust service. A nightly verify CLI diffs both systems against legacy `stock_availability`. The cutover happens only after seven consecutive days of zero drift.

The cutover itself is a single commit per call site that removes the legacy write. Reversible. No "shadow mode forever."

**Why.** The legacy system's bugs are real. Trusting it as a baseline during the parity check would launder them into the new system. Trusting it for cutover without proven parity would import them too.

## Article XI — No hardcoded singletons

No magic warehouse id, no magic supplier id, no magic system user id, no hardcoded device names, no hardcoded LAN IPs, no string-match on storefront prefix or order id prefix. Anywhere in inventory paths. All "defaults" come from explicit configuration that an operator can change without a code edit.

A request that cannot resolve its location, its actor, or its source document **must return an error**, not silently fall back to a singleton. The legacy `Users::get_current_user_config_val('currentwarehouse')` returning `2` when the config is missing is the canonical anti-pattern: every warehouse except #2 broke whenever a user's config was incomplete, and nothing in the call site signalled why.

**Why.** Singleton defaults are invisible — they don't show up in code review, they don't fail under test, they only break in production when the singleton's assumptions become false (a new warehouse, a new tenant, a new supplier). The legacy app has `supplier_id = 274` checked in 30+ places; replacing the value would require auditing every one.

**How to apply.** If you find yourself typing a literal id, a literal prefix, or a literal device name, stop. Either lift the value to configuration or make the failing path return an error.

## Article XII — No channel branching in the engine

`inventory-core`, `inventory-db`, and the service layer of `inventory-api` never match on `ChannelKind`. They never compare a storefront prefix to `'SH'` or `'DZ'`. They never read the channel adapter's URL. Channel-specific behaviour lives **only** in `inventory-sync` adapter implementations.

If a feature appears to need channel-specific logic in the engine (e.g. "Daraz orders ship via DarazCourier"), that logic belongs in the consumer (orders service, shipment service) or in the channel adapter — never in the inventory engine.

**Why.** The legacy app branches on `$order->storefront()->type == 'daraz'` inside the shipment controller. Adding a third channel that needs special handling means another branch in the same file. Within a year the file has a half-dozen channels grafted onto it and the next reader has to learn each one to make any change. Generalisation is the feature.

**How to apply.** Grep new code under `inventory-core/` and `inventory-api/src/handlers/` for `ChannelKind::` and for any string literal that looks like a channel prefix. Findings in those crates fail review.

## Article XIII — All workflow states are named

Transfer status, reservation state, order state, shipment status, return state — all are typed enums in `inventory-core`. No raw integer comparisons (`if status == 10`), no string comparisons (`if status == 'pending'`), no boolean flags pretending to be state (`is_pending && !is_shipped`).

Adding a state is a one-place change to the enum; the compiler then forces every consumer to handle it.

**Why.** The legacy `stock_transfers.status` uses integers `10 / 50 / 80 / 120` compared all over the codebase. Adding a sixth state ("partial receive") would require finding every comparison and updating it; missing one silently breaks the workflow. Constitution Article XIII closes this by construction.

**How to apply.** Every state belongs in `inventory-core` as a `#[derive(Copy, Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]` enum. State transitions go through a `transition` method that returns `Result<State, StateError>`. See `inventory_core::TransferState` for the pattern.

## Amendments

To amend this constitution, open a PR that:

1. Edits this file.
2. Updates the affected ADR under [`adr/`](adr/) (or creates a new one).
3. Lists the consequences for existing code in the PR description.
4. Is reviewed and approved by the project lead.

Amendments are dated and never silently removed. If an article is deprecated, it stays in the file with a `Deprecated <date>: <reason>` note appended.
