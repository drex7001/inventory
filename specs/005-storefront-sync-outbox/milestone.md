# Milestone 005: Storefront Sync Outbox

Status: Draft
Created: 2026-05-29
Target application: Laravel 13 inventory service — outbound channel synchronisation

## Objective

Replace the legacy polling-and-pray stock-update loop with a transactional outbox that makes every ledger write atomically visible to the channel sync worker, ensuring storefronts (Shopify, Daraz, WooCommerce, Manual, POS) are updated reliably, without dual-write or silent loss.

This milestone turns the correct inventory truth established by M001 and the computed display quantities defined by M004 into real outbound sync events on every channel that manages its own stock display.

## Source Context

Domain rules were inherited from the prior Rust design recoverable from git history (decision M001: build in Laravel, not Rust). The outbox schema and the `affects_storefront_qty` gate originate from:

- `crates/inventory-db/migrations/20260601006000_inventory_outbox.up.sql`
- `crates/inventory-core/src/movement.rs`
- `crates/inventory-core/src/channel.rs`
- `crates/inventory-core/src/policy.rs`
- `crates/inventory-sync/src/adapter.rs`
- `crates/inventory-worker/src/outbox.rs`

## Problem

The legacy TES CodeIgniter application maintained a `stock_update_logs` table drained by a `Queue::process_stock_update_logs` polling loop. That approach had three structural failures:

1. **Dual-write window**: the stock mutation and the log insert were separate operations. A crash between them produced stock changes that were never synced to storefronts.
2. **At-most-once delivery**: the polling loop could drop rows if it crashed during processing. There was no retry state, no dead-letter mechanism, and no response record.
3. **Accumulated drift**: because deltas could be lost, storefronts drifted from the real inventory. Operators noticed discrepancies days later and corrected them manually, creating a new drift cycle.

## Outcome

At the end of this milestone:

- Every committed ledger entry that changes a storefront-visible quantity emits one outbox row per affected storefront, written inside the same database transaction as the ledger write.
- A drain worker claims pending outbox rows, calls the appropriate channel adapter, records the response, and retries with exponential backoff on failure.
- Rows that exhaust their retry budget are dead-lettered for operator inspection rather than silently dropped.
- A reconciliation job can compare computed display quantities against channel-reported quantities and emit Set repair outbox rows when they diverge.
- Operational API endpoints let operators inspect the outbox, read channel responses, manually retry dead-lettered rows, and trigger reconciliation per storefront.
- The outbox emit and worker logic are fully exercisable on SQLite in CI; `FOR UPDATE SKIP LOCKED` is documented as a Postgres production optimisation deferred to M007.

## In Scope

- Transactional outbox emit inside the M001 ledger write transaction.
- `inventory_outbox` and `outbox_responses` migrations.
- Outbox drain worker as a Laravel artisan command or queue worker.
- Channel adapter interface with concrete adapters for Shopify, Daraz, WooCommerce, Manual, and POS.
- Exponential backoff, dead-letter status, and response recording.
- Reconciliation command and scheduled trigger.
- Ordering guarantees per `(storefront, sku)` and absolute-qty repair semantics.
- Operational API endpoints for outbox inspection, retry, and reconciliation.
- SQLite-portable claim/lease strategy for tests.
- Pest feature and unit tests for all paths above.

## Out of Scope

- Inbound channel webhooks and channel-to-inventory writes.
- Serial and batch stock sync (M006).
- Postgres `FOR UPDATE SKIP LOCKED` query hardening (M007).
- Postgres RLS policy expansion (M007).
- GraphQL admin API for sync management.
- Full user login and role administration.
- Production cutover from legacy `stock_update_logs`.
- Queue infrastructure beyond the artisan command/scheduler.

## Success Criteria

- `php artisan test` passes with outbox-backed tests on SQLite.
- `npm run build` passes after any asset changes.
- `vendor/bin/pint` reports clean formatting after implementation.
- Every ledger write that passes `affects_storefront_qty()` produces the correct number of outbox rows, one per qualifying storefront, in the same transaction.
- Hidden mode and `manage_stocks = false` produce no outbox row.
- Idempotent emit: duplicate ledger writes with the same idempotency key do not produce duplicate outbox rows.
- Worker retries on 429/5xx and dead-letters after the configured attempt ceiling.
- Response rows are written after every attempt, including failed ones.
- Reconciliation detects and repairs diverged quantities.
- Absolute-qty (Set) rows override accumulated delta drift when both are present.

## Milestone Boundary

This milestone stops at outbound sync correctness. The next milestone is M006: Serial and Batch Tracking. Postgres `FOR UPDATE SKIP LOCKED` hardening and RLS policy expansion are deferred to M007.
