# Inventory Planning Index

Status: Draft
Last updated: 2026-05-29

## Source Note

This file is the planning index for the TES inventory service. Milestone scope is synthesized from:

- The current repository state: a Laravel 13 application skeleton with Pest, Vite, Tailwind, default routes, and default migrations.
- The prior inventory design still recoverable from git history (the deleted Rust workspace under `crates/`): ledger-first stock, rebuildable balances, idempotent writes, tenant isolation, reservations, transfers, channel exposure policies, transactional-outbox sync, serial/batch tracking, and Postgres production hardening.

The Rust design informs domain rules only. The build target is Laravel 13, not Rust (see Milestone 001 `research.md`).

## Roadmap

Each milestone is a self-contained spec-kit packet of nine files (milestone, spec, plan, tasks, data-model, contracts/api, research, quickstart, checklists/requirements). Milestones are strictly ordered; each states its entry assumption and stops at a defined boundary.

| # | Milestone | Adds | Depends on |
|---|-----------|------|-----------|
| 001 | Core Truth + Shadow Parity | Immutable ledger, rebuildable balances, idempotent writes, opening import, receipts/adjustments, balance/ledger reads, legacy snapshot parity, replay verify | — |
| 002 | Reservations + Checkout Safety | Reservation lifecycle, reserve/commit/release, POS sale + scan, reserved/committed/available, expiry reaper, row-lock concurrency | 001 |
| 003 | Transfers + In-Transit Stock | Transfer state machine, shipment/receipt ledger entries, in_transfer/incoming, discrepancies, cancellation reversal | 001, 002 |
| 004 | Channel Policies + Availability | Storefronts, pools, exposure modes, policy resolution, safety stock, `compute_display_quantity` (read-only) | 001, 002 |
| 005 | Storefront Sync (Outbox) | Transactional outbox, drain worker, Shopify/Daraz/Woo/Manual/POS adapters, retries, reconciliation | 001, 004 |
| 006 | Serial & Batch Tracking | Inventory units, batches/expiry, tracking-mode enforcement, expanded StockState (QC/picked/packaged/returned), scan-by-serial | 001 (+ 002, 003, 005) |
| 007 | Production Hardening + Cutover | Postgres RLS, advisory locks, SKIP LOCKED, real auth/roles, live legacy MySQL connector, shadow→primary cutover, observability | 001–006 |

## Spec-Kit Packets

### Milestone 001 — Core Truth + Shadow Parity

- [Milestone](specs/001-core-truth-shadow-parity/milestone.md)
- [Specification](specs/001-core-truth-shadow-parity/spec.md)
- [Implementation Plan](specs/001-core-truth-shadow-parity/plan.md)
- [Tasks](specs/001-core-truth-shadow-parity/tasks.md)
- [Data Model](specs/001-core-truth-shadow-parity/data-model.md)
- [API Contract](specs/001-core-truth-shadow-parity/contracts/api.md)
- [Research Notes](specs/001-core-truth-shadow-parity/research.md)
- [Quickstart](specs/001-core-truth-shadow-parity/quickstart.md)
- [Requirements Checklist](specs/001-core-truth-shadow-parity/checklists/requirements.md)

### Milestone 002 — Reservations + Checkout Safety

- [Milestone](specs/002-reservations-checkout-safety/milestone.md)
- [Specification](specs/002-reservations-checkout-safety/spec.md)
- [Implementation Plan](specs/002-reservations-checkout-safety/plan.md)
- [Tasks](specs/002-reservations-checkout-safety/tasks.md)
- [Data Model](specs/002-reservations-checkout-safety/data-model.md)
- [API Contract](specs/002-reservations-checkout-safety/contracts/api.md)
- [Research Notes](specs/002-reservations-checkout-safety/research.md)
- [Quickstart](specs/002-reservations-checkout-safety/quickstart.md)
- [Requirements Checklist](specs/002-reservations-checkout-safety/checklists/requirements.md)

### Milestone 003 — Transfers + In-Transit Stock

- [Milestone](specs/003-transfers-in-transit-stock/milestone.md)
- [Specification](specs/003-transfers-in-transit-stock/spec.md)
- [Implementation Plan](specs/003-transfers-in-transit-stock/plan.md)
- [Tasks](specs/003-transfers-in-transit-stock/tasks.md)
- [Data Model](specs/003-transfers-in-transit-stock/data-model.md)
- [API Contract](specs/003-transfers-in-transit-stock/contracts/api.md)
- [Research Notes](specs/003-transfers-in-transit-stock/research.md)
- [Quickstart](specs/003-transfers-in-transit-stock/quickstart.md)
- [Requirements Checklist](specs/003-transfers-in-transit-stock/checklists/requirements.md)

### Milestone 004 — Channel Policies + Availability

- [Milestone](specs/004-channel-policies-availability/milestone.md)
- [Specification](specs/004-channel-policies-availability/spec.md)
- [Implementation Plan](specs/004-channel-policies-availability/plan.md)
- [Tasks](specs/004-channel-policies-availability/tasks.md)
- [Data Model](specs/004-channel-policies-availability/data-model.md)
- [API Contract](specs/004-channel-policies-availability/contracts/api.md)
- [Research Notes](specs/004-channel-policies-availability/research.md)
- [Quickstart](specs/004-channel-policies-availability/quickstart.md)
- [Requirements Checklist](specs/004-channel-policies-availability/checklists/requirements.md)

### Milestone 005 — Storefront Sync (Outbox)

- [Milestone](specs/005-storefront-sync-outbox/milestone.md)
- [Specification](specs/005-storefront-sync-outbox/spec.md)
- [Implementation Plan](specs/005-storefront-sync-outbox/plan.md)
- [Tasks](specs/005-storefront-sync-outbox/tasks.md)
- [Data Model](specs/005-storefront-sync-outbox/data-model.md)
- [API Contract](specs/005-storefront-sync-outbox/contracts/api.md)
- [Research Notes](specs/005-storefront-sync-outbox/research.md)
- [Quickstart](specs/005-storefront-sync-outbox/quickstart.md)
- [Requirements Checklist](specs/005-storefront-sync-outbox/checklists/requirements.md)

### Milestone 006 — Serial & Batch Tracking

- [Milestone](specs/006-serial-batch-tracking/milestone.md)
- [Specification](specs/006-serial-batch-tracking/spec.md)
- [Implementation Plan](specs/006-serial-batch-tracking/plan.md)
- [Tasks](specs/006-serial-batch-tracking/tasks.md)
- [Data Model](specs/006-serial-batch-tracking/data-model.md)
- [API Contract](specs/006-serial-batch-tracking/contracts/api.md)
- [Research Notes](specs/006-serial-batch-tracking/research.md)
- [Quickstart](specs/006-serial-batch-tracking/quickstart.md)
- [Requirements Checklist](specs/006-serial-batch-tracking/checklists/requirements.md)

### Milestone 007 — Production Hardening + Cutover

- [Milestone](specs/007-production-hardening-cutover/milestone.md)
- [Specification](specs/007-production-hardening-cutover/spec.md)
- [Implementation Plan](specs/007-production-hardening-cutover/plan.md)
- [Tasks](specs/007-production-hardening-cutover/tasks.md)
- [Data Model](specs/007-production-hardening-cutover/data-model.md)
- [API Contract](specs/007-production-hardening-cutover/contracts/api.md)
- [Research Notes](specs/007-production-hardening-cutover/research.md)
- [Quickstart](specs/007-production-hardening-cutover/quickstart.md)
- [Requirements Checklist](specs/007-production-hardening-cutover/checklists/requirements.md)

## Execution Order

1. Review the milestone and specification for the milestone you are starting.
2. Validate the data model and API contract.
3. Implement tasks in order from that milestone's `tasks.md`.
4. Run the verification commands from the milestone's implementation plan.
5. Confirm the milestone's exit criteria before starting the next milestone. A milestone must not change a prior milestone's ledger semantics, migrations, or domain services.

## Current Decision

Build in Laravel, not Rust. The Rust inventory design informs domain rules, but the current repository is a Laravel application. Migrations are kept SQLite-portable through Milestone 006; Milestone 007 introduces Postgres-specific production features behind a documented test strategy.

## Cross-Milestone Open Questions

Each milestone's `research.md` carries its own open questions. The decisions that span milestones and should be resolved with the inventory lead:

- Canonical default tenant code and the legacy SKU / location identifier mapping (raised in 001, resolved in 007).
- Whether `damaged` and `lost` quantities reduce `on_hand` or are classified inside it (001, 006).
- Reservation TTL configuration — global vs per `source_kind` (002).
- Whether storefront `credentials` are encrypted at rest via Laravel Crypt (004, 005).
- FEFO vs FIFO default batch allocation and expired-batch sale handling (006).
- The dual-write / dual-read adapter location and `SET LOCAL app.tenant_id` permission on managed Postgres (007).
