# Milestone 007: Production Hardening + Cutover

Status: Draft
Created: 2026-05-29
Target application: Laravel 13 inventory service
Depends on: M001, M002, M003, M004, M005, M006 (all must be stable)

## Objective

Harden the inventory service for production operation and execute the staged
cutover from shadow mode to the system of record for TES stock data. After this
milestone, the Laravel service owns stock truth and the legacy CodeIgniter
`stock_availability` table becomes a read-only archive.

The two-word test: **shadow ends**.

## Source Context

This milestone is the terminal milestone of the inventory system design. The
domain was proven across M001–M006:

- M001: Immutable ledger, rebuildable balances, idempotent writes, snapshot
  parity, shadow mode operating under a shared API key.
- M002: Reservations with row-lock concurrency (Postgres advisory locks deferred
  here).
- M003: Transfer orders and in-transit stock.
- M004: Channel inventory policies and display quantity resolution.
- M005: Storefront sync outbox (FOR UPDATE SKIP LOCKED deferred here).
- M006: Serial and batch unit tracking.

Every earlier milestone kept migrations SQLite-portable so the test suite could
run without a Postgres server. That tradeoff was correct while domain rules were
being proven. It is no longer correct when the system is about to take on
production writes: tenant isolation, advisory lock serialization, and live
legacy connectivity are not expressible in SQLite. This milestone introduces
those features as deliberately Postgres-specific layers, with a documented
strategy for preserving the SQLite test posture for the rest of the suite.

## Problem

Flipping a shadow service to source of truth without hardening it first is the
classic incident waiting to happen. The following gaps exist after M001–M006:

1. **No real tenant isolation at the database layer.** Application `WHERE
   tenant_id = ?` clauses are the only boundary. A missing filter silently
   leaks cross-tenant data. RLS is the correct defense-in-depth layer; it
   deferred legitimately until the domain was stable.

2. **Hot-row contention at scale.** M002 used a portable row lock. Under
   concurrent reservation and sale writes against the same (tenant, SKU,
   location), Postgres table-level locks or full row scans replace the precise
   per-hot-row serialization that `pg_advisory_xact_lock` provides.

3. **Single shared API key.** The M001 internal key is fine for shadow mode.
   Before the service is source of truth, per-tenant keys with scopes and
   revocation are required.

4. **Snapshot-based parity only.** M001 proves parity works against imported
   snapshots. Continuous live parity against the legacy MySQL `stock_availability`
   table is needed for the seven-consecutive-day shadow gate and for ongoing
   drift monitoring during the cutover window.

5. **No cutover process.** Flipping a shadow mode service to source of truth
   requires dual-write coordination, freeze windows, a rollback plan, per-tenant
   phasing, and explicit stop-legacy-writes criteria. None of this was needed
   before the domain was proven.

6. **Observability gaps.** Health endpoints, metrics, alerting thresholds, and
   runbooks for operations were correctly deferred until the system was worth
   operating. They are blocking production.

## Outcome

At the end of this milestone:

- Every domain table is protected by Row-Level Security; a query without a
  tenant context returns zero rows rather than leaking data.
- Advisory locks serialize the reservation/commit/sale hot path per
  (tenant, SKU, location) without table-level contention.
- Per-tenant API keys with scopes replace the shared M001 key; existing
  integrations migrate without downtime via a grace-period dual-auth window.
- A read-only live connector to legacy MySQL provides continuous parity drift
  reports, feeding the shadow-gate exit criteria.
- Cutover has been executed: dual-write is active, per-tenant or per-SKU
  phasing enabled, and the final stop-legacy-writes gate has been passed.
- Health, readiness, metrics, and alerting are in place.
- The legacy `stock_availability` table is read-only archive; the Laravel
  service is the production system of record.

## In Scope

- Postgres Row-Level Security on every domain table.
- Advisory lock helper functions and integration into the reservation/commit/sale
  write path.
- FOR UPDATE SKIP LOCKED on the M005 outbox drain path.
- Per-tenant `api_keys` table, scopes, key rotation, and admin endpoints.
- User role administration (import, adjust, transfer, manage policies, cutover).
- Migration from the shared M001 `X-Inventory-Api-Key` header.
- Live read-only legacy MySQL connector for continuous parity.
- Staged shadow-to-primary cutover: dual-write, per-tenant/per-SKU phasing,
  freeze window, documented rollback plan, stop-legacy-writes gate.
- Health and readiness endpoints (`/api/inventory/health/live`,
  `/api/inventory/health/ready`).
- Metrics: outbox lag, reservation reaper lag, drift counts, projection
  throughput.
- Alerting thresholds and runbook stubs for on-call use.
- Index review across all tables from M001–M006.
- Hot-row contention tests and balance projection throughput targets.
- Resolution of all M001 open questions.
- Cutover status and advance endpoints.
- Post-cutover operations planning reference (boundary document only).

## Out of Scope

- Legacy `stock_availability` table decommission (data archiving, column drops,
  table rename). That is post-cutover operations, covered by the boundary
  section of this spec.
- GraphQL admin API.
- New storefront channel adapters.
- New tracking types beyond M006.
- Billing, subscription, or multi-organization management.
- Zero-downtime Postgres major version upgrades.
- Multi-region replication.

## Success Criteria

- `php artisan test` passes with both the SQLite suite and a Postgres CI lane.
- RLS is enabled on all domain tables; a test using a raw query without
  `SET LOCAL app.tenant_id` returns zero rows.
- Advisory lock integration test proves that two concurrent reservation writes
  for the same (tenant, SKU, location) serialize without deadlock.
- Per-tenant API key auth works end-to-end; the shared M1 key is rejected after
  the grace period when disabled.
- Live legacy connector produces a drift report against the real legacy MySQL
  database in the staging environment.
- Cutover gate: seven consecutive business days with zero unexplained drift
  (carried from M001 shadow exit criteria) before the advance-to-production step
  is permitted.
- All M001 open questions are answered in `research.md`.

## Milestone Boundary

This milestone ends when the Laravel service is the production system of record.

**Next: post-cutover operations.** Legacy decommission (archiving legacy tables,
removing dual-write shims, decommissioning the CodeIgniter inventory code path)
is deliberately out of scope here. That work starts only after this milestone
has been stable in production for an agreed stabilization period (recommended:
two to four weeks with daily drift monitoring at zero).
