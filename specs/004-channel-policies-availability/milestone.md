# Milestone 004: Channel Policies and Availability

Status: Draft
Created: 2026-05-29
Target application: Laravel 13 inventory service
Depends on: M001 (ledger + balances), M002 (available, reserved, committed)

## Objective

Give each storefront an independent, admin-controlled policy that determines exactly what quantity figure — or no figure at all — is shown to customers, without touching the ledger. This milestone is the last read-model layer before stock figures leave the inventory service.

The legacy TES application had one mode: push the raw warehouse `on_hand` count to every sales channel simultaneously. This milestone replaces that with a declarative policy tree that resolves per storefront, per SKU, and optionally per location group.

## Source Context

Milestone scope was synthesised from:

- The current repository state: M001 stable, M002 reservations and commit/POS in spec, M003 transfers in spec.
- The prior Rust inventory design recoverable from git history: `crates/inventory-core/src/channel.rs`, `crates/inventory-core/src/policy.rs`, `crates/inventory-db/migrations/20260601005000_storefronts_and_policies.up.sql`.
- Direct product feedback: TES sells on Shopify, Daraz, WooCommerce, and in-store POS simultaneously. The channels need different quantities — Daraz needs a capped figure, Shopify can show full sellable, POS is status-only, an outlet storefront wants adjusted (sellable minus a buffer) — and the old single-mode push caused over-selling incidents and manual stock holds.

## Problem

Every sales channel sharing one raw warehouse count causes three classes of failure:

1. Over-selling: a channel that should show status-only receives the full sellable number and accepts orders the warehouse cannot fulfil.
2. Invisible holds: safety stock and channel buffers are managed as spreadsheet notes outside the system and applied manually before each push.
3. Silent fallback: when a request names an unknown location the old code fell through to the first warehouse in the list, creating phantom stock reads from the wrong warehouse.

## Outcome

At the end of this milestone:

- Storefronts are first-class entities with a stable code, channel kind, location pool, and credential blob.
- Each storefront has an ordered, time-windowed set of policies that resolve to one of seven exposure modes for any SKU.
- Safety stocks are stored per tenant, SKU, and location and feed directly into Adjusted-mode calculations.
- A `display-quantities` read endpoint previews exactly what would be pushed, including the mode used, the policy that resolved it, and a human-readable reason string.
- Multi-location storefronts aggregate across eligible locations; single-location storefronts pick the one named or the default.
- No stock figure is pushed anywhere in this milestone. The outbox push to external channels is Milestone 005.

## In Scope

- `storefronts` table and CRUD.
- `storefront_locations` M2M with a single enforced primary row.
- `channel_inventory_policies` table with full mode discriminator, priority, active window, and CRUD.
- `safety_stocks` table with admin-set read/write.
- `compute_display_quantity` service: pure projection of balances through a resolved policy.
- Location resolution with no silent fallback.
- `DisplayQuantity` read model with `qty`, `mode_used`, `policy_applied`, and `reason`.
- `GET /api/inventory/storefronts/{code}/display-quantities` preview endpoint.
- Storefront, policy, and safety-stock admin endpoints.
- Pest tests for all seven modes, policy resolution edge cases, and location resolution errors.

## Out of Scope

- Pushing computed quantities to Shopify, Daraz, WooCommerce, or any external channel API.
- Outbox table and sync worker (Milestone 005).
- GraphQL admin API.
- Full user login and role administration.
- Production-specific Postgres row-level security.
- Reservation and transfer movement types (M002, M003).

## Success Criteria

- `php artisan test` passes with database-backed policy and display tests.
- `npm run build` passes after any asset changes.
- `vendor/bin/pint` reports clean formatting.
- All seven `ChannelExposureMode` formulas are tested with known inputs and expected outputs.
- Policy resolution tests cover: highest priority wins, specificity tie-break, active window boundaries, no matching policy falls back to Sellable, `manage_stocks = false` produces correct response.
- Location resolution tests cover: named location valid, named location not in M2M rejected, no name uses default, no name and no default returns `inventory.no_eligible_location`.
- `display-quantities` response includes `qty`, `mode_used`, `policy_applied`, and `reason` for every SKU.

## Milestone Boundary

This milestone stops at read-model computation. The only write that touches stock quantities is `safety_stocks` admin CRUD, which is not a ledger write. The next milestone (005) introduces the outbox table and the sync worker that reads `display-quantities` and pushes to external channel APIs.
