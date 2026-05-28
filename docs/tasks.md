# Tasks — TES Inventory Engine

> **What this document is.** The main tasks at the abstract level. Each task is a milestone (M*N*) with a clear definition of done. Sub-tasks deliberately not enumerated — they'll land in milestone-specific task files as each one is planned in detail.
>
> Read [`spec.md`](spec.md) for the *what*, [`architecture.md`](architecture.md) for the *how*, and [`integrations.md`](integrations.md) for *who consumes the engine and how*. This file is the *when and in what order*.

## Status legend

- ☐ Not started
- ◐ In progress
- ✅ Done
- ⏸ Paused / blocked

## M0 — Scaffold ✅

Lay down the Cargo workspace, write the algebraic heart of `inventory-core` (enums, balance projection, policy function), write the foundational Postgres migrations, stub the remaining crates, and verify everything compiles and the pure-domain tests pass.

**Done:** 9 crates, 9 migrations, 29 tests passing, `cargo build --workspace` clean.

**Artefacts:** [`crates/inventory-core/src/`](../crates/inventory-core/src/), [`crates/inventory-db/migrations/`](../crates/inventory-db/migrations/), [`crates/inventory-core/tests/`](../crates/inventory-core/tests/).

---

## M1 — Core Truth ☐

Stand up the ledger and the projection as a running service. Implement the minimum REST surface needed for stock-in, adjustments, and balance reads. Build the migration CLI that seeds Postgres from the legacy MySQL `stock_availability`. Run in shadow mode against the legacy module.

**Includes (abstract):**
- Postgres repositories with write-through projection inside transactions.
- First REST handlers (receipts, adjustments, balances, availability with Sellable mode).
- Multi-tenant context middleware + RLS enforcement.
- Auth (API key + JWT skeleton).
- `inventory-cli migrate-mysql` and `inventory-cli verify` tools.
- Replay-projection integration test.
- Shadow-mode verify job runnable nightly.

**Done when:**
- All M1 REST endpoints pass integration tests against a testcontainers Postgres.
- The replay test rebuilds `inventory_balances` from the ledger byte-identically.
- `inventory-cli verify` produces zero drift against a copy of TES MySQL for 7 consecutive days.

**Scope guardrails (defer to M2/M3):**
- Reservations and commitments (M2).
- Exposure modes beyond Sellable (M2).
- Outbound storefront sync (M2).
- Batches and expiry (M3).
- Serial-number lifecycle UI (M3).

---

## M2 — Multi-Storefront + Cutover ☐

Add the policy engine for per-storefront exposure, the reservation/commit/fulfill lifecycle, and the outbox-based outbound sync to Shopify and Daraz. Cut the legacy POS and online order flows over to the Rust service in a single, reversible release.

**Includes (abstract):**
- All seven `ChannelExposureMode` variants live behind `GET /v1/availability`.
- Reservation endpoints (`/v1/reservations`, `/v1/reservations/:id/commit`, `/v1/reservations/:id/release`).
- Order endpoints (`/v1/orders/:id/fulfill`, `/v1/orders/:id/cancel`).
- Reservation reaper (background task).
- Outbox table + worker; `LISTEN/NOTIFY` wakeup; exponential backoff.
- Shopify adapter implementing GraphQL `inventoryAdjustQuantities` / `inventorySetQuantities`.
- Daraz adapter implementing the equivalent endpoints.
- PHP-side [`InventoryService.php`](../../tops/application/libraries/InventoryService.php) with method signatures isomorphic to the legacy `Stock_availability` / `Inventory_mdl` mutators.
- Per call-site cutover commits removing legacy writes; PHP reads now come from the Rust service.
- Chaos integration test passes deterministically.

**Done when:**
- TES POS, Shopify, and Daraz run on Rust for 7 consecutive days with no reconciliation discrepancies.
- The legacy `stock_availability` table is DB-level read-only.
- `Queue::process_stock_update_logs` is removed from the PHP codebase.

**Scope guardrails:**
- WooCommerce and Manual-only storefronts (M3).
- Batch/lot expiry handling (M3).
- Backorder lead-time forecasting beyond the simple capped sum (M3).

---

## M3 — Advanced ⏸ (deferred until M2 ships)

Round out the engine: batches and expiry, the WooCommerce + Manual adapters, backorder mode with real lead-time-aware quantities, full admin GraphQL reporting, and an optional custom-rule expression evaluator if business demand confirms.

**Includes (abstract):**
- Batch and lot tracking with expiry-aware sourcing (FEFO).
- WooCommerce adapter; Manual adapter wired to in-house storefronts.
- Backorder mode driven by real incoming PO ETAs.
- `inventory-graphql` schema expanded for admin reporting: time-series ledgers, balance drilldowns, reservation activity, outbox health.
- Admin mutations (`forceAdjust`, `setSafetyStock`, `upsertPolicy`).
- Optional: expression-based exposure rules (if requested).

**Done when:** scoped during M2 wind-down.

---

## Conventions for opening sub-tasks

When a milestone moves from ☐ to ◐:

1. Create `specs/M{N}-{slug}/tasks.md` with the milestone's sub-tasks.
2. Reference any new architectural decisions as new ADR files in [`adr/`](adr/).
3. Link the milestone's PRs back to the relevant FR-numbers in [`spec.md`](spec.md).
4. When ◐ → ✅, summarize what shipped in a one-paragraph note appended here.

This keeps the abstract roadmap stable while the detailed task breakdowns stay close to the code that implements them.
