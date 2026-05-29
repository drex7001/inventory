# Milestone 002: Reservations + Checkout Safety

Status: Draft
Created: 2026-05-29
Target application: Laravel 13 inventory service
Depends on: Milestone 001 (Core Truth + Shadow Parity)

## Objective

Add soft-hold reservation management and checkout-safe stock deduction to the inventory service, so that concurrent POS terminals, online carts, and order-management flows can never oversell stock.

This milestone builds directly on the M001 ledger and balance projection. It does not change ledger semantics or the projection engine; it adds new movement types and a new `reservations` entity whose lifecycle drives those movements.

## Entry Assumption

M001 ledger projection, idempotency, balance reads, and replay verification are stable. No changes to M001 migration files, M001 domain services, or M001 API routes are made in this milestone.

## Source Context

Scope was synthesized from:

- The M001 packet (`specs/001-core-truth-shadow-parity/`), whose ledger and balance foundations are the hard dependency.
- The prior Rust design recoverable from git history, specifically:
  - `crates/inventory-core/src/reservation.rs` — Reservation struct, ReservationState, ReservationSource, is_expired predicate.
  - `crates/inventory-core/src/movement.rs` — Reserve, ReleaseReservation, Commit, ReleaseCommitment, PosSale, SaleShipment movement types and their projection semantics.
  - `crates/inventory-core/src/balance.rs` — `recompute_available` formula; `first_negative` tripwire; projection rules per movement type.
  - `crates/inventory-db/migrations/20260601004000_reservations.up.sql` — reservations table, source_kind/source_data design, reaper scan index.
  - `crates/inventory-api/src/handlers/pos.rs` — quick-sale vs cart-commit flow intent.
  - `crates/inventory-db/migrations/20260601008000_advisory_lock_helpers.up.sql` — Postgres advisory lock approach (deferred to M007).
  - `crates/inventory-worker/src/reaper.rs` — batch-style reaper with SKIP LOCKED concurrency design.

## Problem

Without soft holds, concurrent checkouts race against the same available stock. The legacy `stock_availability` model had no expiring reservation concept; it permitted negative `sellable_qty`, a documented problem in the audit CSV from 2026-02-11. POS terminals performing quick sales and online carts reserving the same unit had no mutual exclusion.

## Outcome

At the end of this milestone:

- Reservations can be created, committed, and released with full lifecycle tracking.
- The balance projection tracks `reserved` and `committed` separately from `on_hand`.
- `available` is computed as `on_hand - committed - reserved - safety_stock - damaged - quality_control` and is never negative for an accepted write.
- Expired pending reservations are released by a scheduled artisan command so oversold stock cannot reach checkout.
- POS quick-sale and cart-to-commit flows run inside a database transaction with a row lock on the balance row.
- Idempotency guarantees from M001 are extended to reservation creation.

## In Scope

- `reservations` table with full lifecycle columns.
- Reservation sources: cart, pos, order_hold, transfer_hold.
- Movement types added to the ledger: Reserve, ReleaseReservation, Commit, ReleaseCommitment, PosSale, SaleShipment.
- Balance projection update for the new movement types.
- Idempotent reservation creation.
- Reservation expiry reaper artisan command.
- POS scan endpoint.
- POS quick-sale endpoint (no prior reservation).
- POS cart-commit endpoint (reserve then commit then sale).
- Reservation CRUD read endpoints.
- Balance response extended to expose `reserved`, `committed`, and `available`.
- Pest tests for every lifecycle edge case.

## Out of Scope

- Transfers (Milestone 003).
- Storefront channel sync (Milestone 004).
- Shopify or Daraz reservation hooks.
- Serialized or batch-tracked stock movements.
- Postgres advisory lock functions (Milestone 007 production hardening).
- Full user login, role administration, or POS JWT scopes.
- GraphQL admin API.
- Production cutover or RLS.

## Success Criteria

- `php artisan test` passes with reservation, POS, and expiry-reaper tests.
- `npm run build` passes after any asset changes.
- `vendor/bin/pint` reports clean formatting after implementation.
- Over-reservation is rejected: a write that would make `available` negative is refused with `inventory.insufficient_available`.
- Expired reservations cannot be committed: attempting to commit an expired reservation returns `inventory.reservation_expired`.
- Idempotent reservation creation: retrying with the same key returns the original reservation; a conflicting payload returns 409.
- The reaper command releases all expired pending reservations and creates ReleaseReservation ledger entries.
- Replay verification (M001) still passes after all M002 movements are applied.
- POS quick-sale and cart-commit flows complete atomically under concurrent test load.

## Milestone Boundary

This milestone stops at reservation lifecycle and POS checkout safety. It does not introduce inter-warehouse transfers, channel sync, or production-grade Postgres advisory locks. The next milestone is Milestone 003: Transfers + In-Transit Stock.
