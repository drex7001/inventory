# Milestone 001: Core Truth + Shadow Parity

Status: Draft
Created: 2026-05-29
Target application: Laravel 13 inventory service skeleton

## Objective

Build the first working inventory slice that makes the Laravel application the auditable source of truth for stock balances while still running in shadow mode beside the legacy TES inventory tables.

This milestone proves the domain foundations before checkout, reservations, transfers, storefront sync, or cutover depend on the new service.

## Source Context

`plan.md` was empty when this milestone was created. Scope was synthesized from:

- The current repository state: a fresh Laravel 13 application with Pest, Vite, Tailwind, default routes, and default migrations only.
- The prior inventory design recoverable from git history: ledger-first stock, rebuildable balances, idempotent writes, tenant isolation, legacy MySQL parity checks, storefront policy later.

## Problem

TES needs inventory data that can be trusted by POS, storefronts, warehouses, and future integrations. The legacy stock model can drift because stock is not represented as an immutable movement ledger with deterministic balance projections.

## Outcome

At the end of this milestone:

- Stock movements are recorded as immutable ledger entries.
- Current stock balances are projected from ledger writes.
- Opening balances and manual corrections can be imported from legacy data.
- Operators and integrating services can read current balances and ledger history.
- The service can compare its balances against a legacy snapshot and report drift.
- Tests prove that replaying ledger entries rebuilds the same balances.

## In Scope

- Laravel inventory domain schema.
- Tenant, actor, SKU, and location foundations.
- Append-only stock ledger entries.
- Write-through inventory balance projection.
- Opening balance import.
- Receipt and manual adjustment movements.
- Balance and ledger read APIs.
- Simple internal API key authentication.
- Legacy snapshot import and parity report.
- Replay verification command or service.
- Pest tests for domain rules, API behavior, idempotency, and replay.

## Out of Scope

- Checkout reservations.
- Reservation expiry workers.
- Shopify, Daraz, POS, or marketplace sync.
- Transfer orders and in-transit stock.
- GraphQL admin API.
- Full user login and role administration.
- Production cutover from legacy writes.
- Postgres-only row locks or RLS. Keep milestone migrations portable enough for SQLite-based tests.

## Success Criteria

- `php artisan test` passes with database-backed inventory tests.
- `npm run build` passes after any UI or asset changes.
- `vendor/bin/pint` reports clean formatting after implementation.
- Every stock write requires an idempotency key and returns the same result on retry.
- Balance reads match the sum of accepted ledger entries.
- Replay verification can rebuild balances without drift.
- Legacy snapshot parity can produce a report with zero drift for matching input and explicit drift rows for mismatches.
- Shadow mode can be run for seven consecutive business days with zero unexplained drift before the next milestone starts.

## Milestone Boundary

This milestone stops at proof of inventory truth. The next milestone should introduce reservations and checkout safety only after this milestone shows that ledger projection, import, replay, and parity reporting are stable.
