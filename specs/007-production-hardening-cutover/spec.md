# Feature Specification: Production Hardening + Cutover

Feature: Production Hardening + Cutover
Status: Draft
Created: 2026-05-29
Milestone: 007

## Overview

Harden the TES inventory service for production operation and execute the staged
cutover that makes it the authoritative source of stock truth, retiring the
legacy CodeIgniter `stock_availability` table as writable state.

This milestone is deliberately the last. M001–M006 built and proved the domain.
M007 closes the gap between "proven in shadow" and "trusted in production" by
adding the database-level guarantees, real authentication, live legacy
visibility, operational observability, and a disciplined cutover process that
every production system of record requires.

The feature is API-first. Administration UI extensions are deferred.

## Why This Milestone

The domain is proven. The data is correct. The tests pass. None of that is
enough to flip a shadow service to source of truth safely. Three things remain:

1. **Defense in depth.** The application layer is correct, but a single
   application bug, a raw query in a migration, or an ad-hoc psql session can
   leak cross-tenant data. RLS and advisory locks are the database's last line
   of defense. They must exist before the service handles production writes.

2. **Trust and access control.** A shared API key is acceptable in shadow mode
   because mistakes have no consequences. Production requires per-tenant keys
   with revocation, scopes, and audit trails.

3. **A reversible path.** Cutover without a tested rollback plan is a gamble.
   Dual-write coordination, phased rollout, and documented stop-criteria ensure
   the team can reverse course if drift is discovered after the gate.

## Users

- Platform engineer: enables RLS, deploys advisory lock functions, rotates API
  keys, monitors drift dashboards.
- Inventory lead: approves cutover advancement, reviews drift reports, signs off
  on per-tenant cutover.
- Warehouse operator: continues recording movements through the same API surface
  with no behavioral change visible from M006.
- Integrating service: rotates to a per-tenant scoped API key before or during
  the grace period.
- On-call engineer: uses health/readiness endpoints and runbooks during
  incidents.

## User Stories

### US1: Tenant Data Isolation at the Database Layer

As a platform engineer, I need every query against a domain table to be bounded
by tenant context at the database layer so that a missing application `WHERE`
clause or a raw query returns zero rows instead of leaking cross-tenant data.

Acceptance criteria:

- Given RLS enabled and `app.tenant_id` not set in the session, a SELECT on any
  domain table returns zero rows.
- Given `SET LOCAL app.tenant_id = 'tenant-a'`, the same SELECT returns only
  tenant-a rows.
- Given a request missing the tenant header, the middleware refuses the request
  before any query runs.
- A Pest test using `DB::statement('SELECT * FROM inventory_balances')` with no
  tenant context returns an empty result on Postgres.

### US2: Advisory Lock Serialization on Hot Rows

As a platform engineer, I need concurrent reservation and sale writes for the
same (tenant, SKU, location) to serialize against a per-row advisory lock so
that balance projection is correct under load without table-level contention.

Acceptance criteria:

- Given two concurrent transactions both calling `inv_lock_balance(tenant, sku,
  location)`, the second blocks until the first commits.
- Given a deadlock scenario where two transactions acquire locks in opposite
  order, Postgres detects and rejects the deadlock within the configured
  deadlock timeout.
- Given the outbox drain, `FOR UPDATE SKIP LOCKED` is used so that a locked row
  is skipped rather than blocked.
- A test with concurrent writes proves that the final balance equals the sum of
  all accepted deltas.

### US3: Per-Tenant API Key Management

As an integrating service, I need to authenticate with a per-tenant scoped API
key so that my key can be revoked without affecting other tenants or services.

Acceptance criteria:

- Given a valid per-tenant API key with the required scope, the request is
  authenticated.
- Given a revoked API key, the request is rejected with `401`.
- Given a key without the required scope, the request is rejected with `403`.
- Given the grace period is active, both the M001 shared key and a per-tenant
  key are accepted.
- Given the grace period has ended and shared key auth is disabled, the shared
  key is rejected.
- Key creation returns the raw key exactly once; subsequent reads show prefix
  and metadata only.

### US4: User and Role Administration

As an inventory lead, I need to assign roles to users so that only authorized
people can perform sensitive operations like adjustment, cutover advancement, and
policy management.

Acceptance criteria:

- Given a user with the `inventory.adjust` scope, adjustment endpoints accept
  requests using that user's credential.
- Given a user without `inventory.cutover`, the cutover advance endpoint returns
  `403`.
- Given a role change, the new permission takes effect on the next request
  without a service restart.

### US5: Live Legacy Parity Connector

As a platform engineer, I need a read-only live connector to the legacy MySQL
`stock_availability` table so that continuous parity drift reports are generated
without requiring manual snapshot uploads.

Acceptance criteria:

- Given a scheduled parity job, a drift report is created at least every 15
  minutes during the shadow window.
- Given the legacy MySQL connection is unavailable, the drift job records a
  `connector_unavailable` report and does not crash.
- Given a row in legacy with a SKU or location that does not exist in the new
  system, the drift line is classified `unmapped_reference`.
- Drift counts are exposed in the metrics endpoint.
- The connector never writes to the legacy database.

### US6: Staged Shadow-to-Primary Cutover

As an inventory lead, I need a controlled, reversible process to flip the system
from shadow mode to source of truth, tenant by tenant or SKU group by SKU group,
so that risk is bounded and rollback is always possible.

Acceptance criteria:

- Given the shadow gate has not been passed (fewer than seven consecutive
  business days of zero unexplained drift), the cutover advance endpoint returns
  `422` with `inventory.cutover.gate_not_passed`.
- Given the shadow gate has been passed, an authorized user can advance a tenant
  from `shadow` to `dual_write` phase.
- Given `dual_write` is active, every stock write is applied to both the legacy
  MySQL path and the new service within the same logical operation.
- Given `dual_write` is active and drift is detected, automatic promotion to
  `primary` is blocked and an alert is raised.
- Given an operator calls rollback, the tenant reverts from `dual_write` to
  `shadow` and a rollback event is recorded.
- Given `stop_legacy_writes` criteria are met (seven consecutive business days of
  zero unexplained drift in `dual_write` phase), an authorized user can advance
  to `primary`.
- Given a tenant in `primary` phase, the legacy write path is bypassed.

### US7: Health and Readiness Endpoints

As an on-call engineer, I need health and readiness endpoints so that
orchestration systems and alerting can detect degraded states before users are
impacted.

Acceptance criteria:

- `GET /api/inventory/health/live` returns `200` when the process is alive.
- `GET /api/inventory/health/ready` returns `200` when the database connection
  pool and legacy connector (if enabled) are functional.
- `GET /api/inventory/health/ready` returns `503` when the database is
  unreachable.
- Health endpoints do not require authentication.

### US8: Observability and Alerting

As an on-call engineer, I need metrics and alerting thresholds so that I can
detect and respond to anomalies before they become outages.

Acceptance criteria:

- A metrics endpoint exposes outbox pending count, reservation reaper lag,
  drift count from the last parity run, and balance projection throughput.
- Given outbox pending count exceeds 500, an alert fires.
- Given the last parity run is more than 30 minutes old, a staleness alert fires.
- Given drift count in the last parity run is non-zero, a drift alert fires.

## Functional Requirements

- FR-001: The system MUST enable Row-Level Security on every domain table
  introduced in M001–M006. Why: a missing application `WHERE` clause must not
  leak cross-tenant data; RLS is the database's last line of defense.
- FR-002: The system MUST issue `SET LOCAL app.tenant_id = ?` at the start of
  every request transaction so that RLS policies evaluate correctly for that
  request only. Why: `SET LOCAL` is scoped to the transaction; `SET` would
  bleed across connection-pool reuse.
- FR-003: The system MUST provide `inv_lock_key` and `inv_lock_balance` Postgres
  functions that hash (tenant, SKU, location) to a deterministic bigint and
  acquire a transaction-scoped advisory lock. Why: serializes the hot-row write
  path without blocking unrelated rows on the same table.
- FR-004: The reservation create, commit, and release write path MUST call
  `inv_lock_balance` before reading or mutating `inventory_balances`. Why:
  eliminates the TOCTOU race between the M002 balance check and the UPDATE.
- FR-005: The M005 outbox drain query MUST use `FOR UPDATE SKIP LOCKED`. Why:
  multiple drain workers can run safely; a locked row is skipped rather than
  serializing all workers behind one slow outbox entry.
- FR-006: The system MUST provide an `api_keys` table with per-tenant scope
  arrays, prefix, hashed secret, and revocation timestamp. Why: the M001 shared
  key cannot be revoked per-tenant; a compromise requires rekeying all integrations.
- FR-007: The system MUST expose API key management endpoints (create, list,
  revoke) gated to the `inventory.admin` scope. Why: key lifecycle must be
  auditable via API, not only via database access.
- FR-008: The system MUST support a configurable grace period during which both
  the M001 shared key and per-tenant keys are accepted. Why: existing integrations
  need time to rotate without a hard cutoff causing downtime.
- FR-009: The system MUST provide a roles and scopes model for user
  administration. Why: before becoming source of truth, sensitive operations
  (adjust, cutover, policy-manage) must require explicit authorization, not
  implicit trust.
- FR-010: The system MUST provide a read-only live connector to the legacy MySQL
  `stock_availability` table. Why: snapshot-import parity was correct for shadow
  proof-of-concept; continuous live parity is required for the cutover exit gate.
- FR-011: The live connector MUST be scheduled and MUST produce drift report rows
  in the same format as M001 parity reports. Why: the drift dashboard and M001
  exit gate tooling must work without modification.
- FR-012: The live connector MUST fail gracefully when the legacy MySQL
  connection is unavailable, recording a `connector_unavailable` classification
  and resuming on the next scheduled run. Why: the legacy system may be under
  maintenance; the new service must not fail because of legacy infrastructure.
- FR-013: The system MUST provide a `cutover_phases` table recording the current
  cutover phase per tenant: `shadow`, `dual_write`, `primary`. Why: per-tenant
  phasing allows a cautious rollout and precise rollback.
- FR-014: Advancement from `shadow` to `dual_write` MUST be gated on the shadow
  exit criterion: seven consecutive business days with zero unexplained drift.
  Why: this gate was committed in M001 as the trust threshold; it must be
  enforced programmatically, not just checked manually.
- FR-015: Advancement from `dual_write` to `primary` MUST be gated on a second
  seven-consecutive-business-day zero-drift window observed during `dual_write`
  phase. Why: dual-write introduces a new class of consistency risk; the gate
  must reset when the phase changes.
- FR-016: The system MUST record a `cutover_events` log for every phase change,
  gate check, and rollback. Why: incident review and audit require a durable
  record of what changed and when.
- FR-017: The cutover rollback path MUST revert a tenant from `dual_write` to
  `shadow` without data loss. Why: forward-only cutover processes create
  catastrophic incentives; rollback must be as easy as advance.
- FR-018: When a tenant is in `dual_write` phase, stock writes MUST be applied
  to the new service first; the legacy write is applied in the same request
  lifecycle but is non-authoritative. Why: the new service must be consistent
  even if the legacy write fails; the reverse would keep the legacy system
  authoritative and defeat the cutover.
- FR-019: The system MUST provide health/live and health/ready endpoints that do
  not require authentication. Why: orchestration probes run before auth
  credentials are available.
- FR-020: The system MUST expose a metrics endpoint at
  `GET /api/inventory/metrics` for outbox lag, reaper lag, drift counts, and
  projection throughput. Why: operations cannot respond to incidents without
  observable system state.
- FR-021: Postgres-specific migrations (RLS, advisory lock functions, `FOR UPDATE
  SKIP LOCKED` views) MUST be guarded by a driver check and MUST NOT run on
  SQLite. Why: the SQLite test suite must continue to pass for the entire
  M001–M006 domain test surface.
- FR-022: A Postgres CI lane MUST run the Postgres-specific migrations and their
  integration tests. Why: RLS and advisory lock behavior cannot be tested on
  SQLite; a separate lane proves these features work before production deployment.
- FR-023: The system MUST perform an index review across all tables added in
  M001–M006 and add or modify indexes where hot-path query plans are
  suboptimal. Why: balance and outbox queries become hot at production write
  volumes; missing indexes cause table scans that degrade under load.
- FR-024: The system MUST provide a documented rollback plan with step-by-step
  instructions for reverting from `dual_write` to `shadow`. Why: a rollback plan
  that exists only as tribal knowledge is not a rollback plan.
- FR-025: The system MUST resolve all M001 open questions and record recommended
  answers in `research.md`. Why: open questions about canonical tenant codes,
  legacy identifiers, and seeded actors block production configuration.

## Non-Functional Requirements

- NFR-001: RLS must not measurably degrade balance read or write latency. Target:
  p99 latency increase from adding RLS must be under 5 ms on a warm connection
  pool against a representative dataset.
- NFR-002: Advisory lock acquisition must not increase reservation write latency
  by more than 10 ms at p99 under normal concurrency (fewer than 50 concurrent
  writers for the same hot row).
- NFR-003: The live legacy connector must not hold a MySQL connection for more
  than 30 seconds per parity run to avoid impacting legacy system load.
- NFR-004: Health endpoints must respond within 200 ms at all times.
- NFR-005: The dual-write phase must not increase stock write latency by more
  than 50 ms at p99 compared to shadow mode, to avoid degrading POS throughput.
- NFR-006: The Postgres CI lane must complete in under 10 minutes so it does not
  block the deployment pipeline.
- NFR-007: The SQLite-based unit and domain test suite must continue to run
  without a Postgres server.
- NFR-008: Key rotation must complete within one request cycle with no downtime
  (grace period overlaps old and new keys).
- NFR-009: The cutover state machine must be idempotent: calling advance twice
  in the same phase returns the current phase without error.
- NFR-010: Metrics must not require an external time-series database for basic
  alerting; a polling endpoint is sufficient for M007.

## Key Entities

- `api_keys`: per-tenant key with prefix, hashed secret, scopes, and revocation.
- `inventory_roles`: role definitions and scope arrays.
- `user_inventory_roles`: assignment of roles to users within a tenant.
- `cutover_phases`: current cutover phase per tenant with timestamps.
- `cutover_events`: immutable log of phase changes, gate checks, and rollbacks.
- `legacy_connector_runs`: log of live connector runs with status and row counts.
- Health probe: live and ready status with dependency checks.
- Drift metric: count of non-matched rows from the most recent parity run.

## Edge Cases

- RLS with `SET LOCAL app.tenant_id` omitted: all rows silently hidden; the
  service must panic or return an error rather than returning incorrect empty
  responses for reads that should have data.
- Advisory lock deadlock: two transactions acquire locks for (A, B) and (B, A)
  in opposite order; Postgres deadlock detector must resolve within `deadlock_timeout`.
- API key rotation during an in-flight request: the old key must be valid until
  the grace period ends, even if the new key is issued mid-flight.
- Partial cutover rollback: a tenant rolled back from `dual_write` to `shadow`
  mid-operation; in-flight dual writes that partially completed must not corrupt
  the new service's balances.
- Legacy connector unavailable mid-cutover: parity runs should pause and alert
  rather than advancing the gate clock.
- Drift discovered after the gate is passed: the cutover advance endpoint must
  be blocked until a human acknowledges and resets the clock.
- SQLite vs Postgres divergence in tests: a migration that contains `ENABLE ROW
  LEVEL SECURITY` will fail on SQLite; the guard must skip it entirely, not
  partially apply.
- Per-SKU phased rollout: some SKUs in `primary` phase while others are still in
  `shadow` within the same tenant; the write path must route per-SKU, not
  per-tenant only.

## Assumptions

- All M001–M006 milestones are implemented and their tests are passing before
  M007 implementation begins.
- The legacy MySQL `stock_availability` table is accessible from the application
  server via a read-only MySQL connection string configured in `.env`.
- The legacy CodeIgniter application can be modified to call the new inventory
  service as the authoritative write during `dual_write` phase (or the new
  service can write both; the exact adapter is a deployment decision resolved in
  research.md).
- `app.tenant_id` is set as a Postgres session variable at transaction start
  by the middleware; the DB superuser role used by the application pool has
  permission to call `SET LOCAL`.
- `inv_lock_key` and `inv_lock_balance` functions are created in the `public`
  schema or the schema used by the application.
- The advisory lock timeout is configured to a value that surfaces deadlocks
  within 5 seconds without long-hanging transactions.

## Dependencies

- PHP 8.3, Laravel 13, Pest 4 with the Laravel plugin.
- Postgres 15 or later (advisory lock functions, `FOR UPDATE SKIP LOCKED`, RLS
  policy syntax used here are stable since Postgres 9.5, but Postgres 15 is
  the production target).
- A read-only MySQL 5.7+ connection string for the legacy connector.
- A second Pest suite configuration or environment flag to target the Postgres
  CI lane.
- M001–M006 stable implementations.

## Success Metrics

- Zero cross-tenant data leaks in the RLS test suite.
- Zero unexplained drift in the live legacy connector for seven consecutive
  business days before `dual_write` advancement.
- Zero unexplained drift in `dual_write` phase for seven consecutive business
  days before `primary` advancement.
- Reservation write p99 latency increase from advisory lock is under 10 ms.
- All M001 open questions have recommended answers in `research.md`.
- Post-cutover: the legacy `stock_availability` table receives no new writes
  from application code.
