# Feature Specification: Channel Policies and Availability

Feature: Channel Policies and Availability
Status: Draft
Created: 2026-05-29
Milestone: 004

## Why This Milestone

The inventory service can now track correct on-hand, reserved, committed, and available quantities (M001 + M002). That accuracy is wasted if the figure that reaches each sales channel is wrong. TES operates Shopify, Daraz, WooCommerce, and in-store POS concurrently. Each channel has a different commercial agreement, stock-visibility requirement, and over-selling risk profile.

The legacy application solved this with one hard-coded export: push raw `on_hand` from the main warehouse. That decision created over-selling incidents when Daraz accepted orders that were already committed on Shopify, and created invisible manual buffers maintained in spreadsheets. This milestone replaces every hard-coded channel export with a declarative, time-windowed policy tree that resolves to a single `DisplayQuantity` per storefront per SKU, with a machine-readable reason string so every exposure decision can be audited.

## Users

- Channel manager: creates and configures storefronts, attaches eligible locations, sets policies and active windows.
- Inventory lead: sets safety stocks per SKU and location; reviews display-quantity previews before a sync is enabled.
- Sync worker (Milestone 005): calls `display-quantities` read endpoint to decide what to push; skips `qty = null` rows.
- Integrating service / POS: reads display quantities for its own storefront to show correct availability to staff.
- Engineer/operator: reads `reason` and `mode_used` fields to debug unexpected exposure figures.

## User Stories

### US1: Configure a Storefront

As a channel manager, I need to create a storefront record so I can attach locations and policies to it.

Acceptance criteria:

- Given a tenant, code, name, kind, and default location, the system creates one storefront record.
- Given a duplicate code within the same tenant, the system rejects the write with `inventory.storefront_code_taken`.
- Given `manage_stocks = false`, the system stores the storefront but marks it read-only; display-quantity responses include `manage_stocks: false` in the envelope.
- Given an unknown default location, the system rejects the write with a validation error.

### US2: Attach and Manage Eligible Locations

As a channel manager, I need to attach one or more locations to a storefront so the system knows which stock pools to aggregate.

Acceptance criteria:

- Given a valid storefront and location, the system creates a `storefront_locations` row.
- Given the first location attached, the system sets `is_primary = true` automatically if no primary exists.
- Given a request to set-primary, the system removes `is_primary` from the existing primary row and sets it on the target row atomically.
- Given a detach request for the primary location, the system rejects it with `inventory.cannot_detach_primary`.
- Given two set-primary operations on the same storefront, only one row has `is_primary = true`.

### US3: Set a Channel Inventory Policy

As a channel manager, I need to create an inventory policy for a storefront so I can control which exposure mode is used for a SKU or group of SKUs.

Acceptance criteria:

- Given storefront, mode, and priority, the system creates a policy with `sku_id = null` and `location_group_id = null` (tenant default for that storefront).
- Given a `sku_id`, the system creates a SKU-specific policy.
- Given both `sku_id` and `location_group_id`, the system creates the most specific policy variant.
- Given `active_from` and `active_to`, the system stores the window and evaluates it at query time.
- Given `active_to` earlier than `active_from`, the system rejects the write with a validation error.

### US4: Set a Safety Stock

As an inventory lead, I need to set a safety stock quantity for a SKU at a location so that amount is always reserved from channel exposure.

Acceptance criteria:

- Given tenant, SKU, location, and a non-negative integer, the system upserts the safety stock row.
- Given a negative quantity, the system rejects with a validation error.
- Given a subsequent set with a different quantity, the system overwrites the previous value.
- Given a zero quantity, the system stores zero (equivalent to no safety stock).

### US5: Preview Display Quantities

As a channel manager, I need to preview the display quantities for a storefront before enabling sync so I can verify the policies produce the correct exposure figures.

Acceptance criteria:

- Given a valid storefront code and active balances, the system returns one row per SKU with `qty`, `mode_used`, `policy_applied`, and `reason`.
- Given `Hidden` mode, the row has `qty: null` and `reason` explains the skip.
- Given a SKU with no matching policy, the mode is `sellable` and `policy_applied` is null.
- Given a multi-location storefront, quantities are summed across all eligible locations before the formula is applied.
- Given a named location query parameter, quantities are restricted to that location after validation.
- Given a named location not in the storefront's eligible set, the system rejects with `inventory.no_eligible_location`.
- Given a storefront with no `default_location_id` set and no location named in the request, the system returns `inventory.no_eligible_location`.

### US6: Resolve Location for Display

As the system resolving display quantities, I need a strict location resolution order so there is no silent fallback to the wrong warehouse.

Acceptance criteria:

- Given a `location` query parameter naming a valid M2M row, the system uses that location only.
- Given a `location` query parameter naming a location not in the M2M, the system returns `inventory.no_eligible_location`.
- Given no `location` parameter, the system uses `storefront.default_location_id` if set.
- Given no `location` parameter and no default, the system returns `inventory.no_eligible_location` — never silently picks any warehouse.

## Functional Requirements

- FR-001: The system MUST support storefronts as tenant-scoped records with a unique code per tenant.
  Why: Multiple tenants share the service; storefront codes must not collide across tenants.

- FR-002: The system MUST support five storefront kinds: `shopify`, `daraz`, `woocommerce`, `manual`, `pos`.
  Why: Sync adapters in M005 branch on kind; the domain must carry it without inspecting credentials.

- FR-003: Storefronts MUST store credentials as an opaque JSON blob; no domain logic may inspect the blob contents.
  Why: Credentials differ completely by kind. Keeping them opaque means M004 does not depend on any channel API.

- FR-004: The system MUST store a `storefront_locations` row for each eligible source location per storefront.
  Why: A storefront may aggregate stock from multiple warehouses or limit itself to one retail store.

- FR-005: Exactly one `storefront_locations` row per storefront MUST have `is_primary = true`.
  Why: The primary row denotes the default fulfilment location used when no location is named in a request.

- FR-006: The system MUST enforce `default_location_id` on the storefront to match the `is_primary` row in `storefront_locations`.
  Why: Two sources of truth for "the primary location" would drift; they must be kept in sync by the application.

- FR-007: The system MUST implement location resolution in the order: (1) named location validated against M2M, (2) storefront default, (3) error — no silent fallback.
  Why: The legacy code's fallback to warehouse 1 caused phantom reads from the wrong location; making the error explicit forces operators to configure the storefront correctly.

- FR-008: The system MUST store safety stocks per `(tenant_id, sku_id, location_id)` as a non-negative integer.
  Why: Safety stocks are admin-set policy buffers, not movements; they must not enter the ledger.

- FR-009: Safety stock values MUST never be modified by stock movements or balance projection.
  Why: Decoupling admin buffers from physical movements is the whole point; a movement must not silently erode the configured buffer.

- FR-010: The system MUST support seven `ChannelExposureMode` variants: `physical`, `sellable`, `adjusted`, `capped`, `status_only`, `hidden`, `backorder`.
  Why: Each mode corresponds to a real commercial need. Collapsing them into fewer modes would require channel-specific controller code — the exact problem being replaced.

- FR-011: The system MUST compute `physical` as `sum(on_hand)` across visible locations.
  Why: Some channels (e.g. a wholesale portal) need total physical inventory, not net sellable.

- FR-012: The system MUST compute `sellable` as `sum(available)` across visible locations.
  Why: `available` from M001/M002 already subtracts reserved and committed; using it here avoids recomputing the M002 formula.

- FR-013: The system MUST compute `adjusted` as `max(0, sum(available) - buffer - safety_stock)`.
  Why: Channel buffers and safety stocks are operational knobs that reduce exposure below sellable without modifying stock records.

- FR-014: The system MUST compute `capped` as `min(max, sum(available))`.
  Why: Some channels cap displayed quantity to avoid customer disappointment when the number later falls.

- FR-015: The system MUST compute `status_only` as `1` if `sum(available) > 0`, else `0`.
  Why: Certain marketplace integrations accept only in-stock/out-of-stock signals; sending a raw count is an API contract violation.

- FR-016: The system MUST treat `hidden` mode as `qty = null`; the sync worker MUST skip rows where `qty` is null.
  Why: Explicit null separates "zero stock" from "do not sync"; the outbox must not push a zero that overwrites a previous active listing.

- FR-017: The system MUST compute `backorder` as `min(sum(available) + sum(incoming), max_backorder)`.
  Why: Backorder exposure adds incoming stock to the sell-through window but caps at a merchant-set maximum to avoid over-promising.

- FR-018: `channel_inventory_policies` MUST carry `priority` (integer) and resolution MUST select the highest priority active policy.
  Why: Operators need to layer seasonal overrides on top of permanent defaults without deleting the defaults.

- FR-019: When two active policies have equal priority, the system MUST resolve by specificity: `(sku set ? 2 : 0) | (location_group set ? 1 : 0)`. The result is: sku+group (3) > sku (2) > group (1) > fallback (0).
  Why: This rule is deterministic and matches operator intuition — a narrower policy should always win.

- FR-020: When no active policy matches a storefront+SKU, the system MUST fall back to `sellable` mode with `policy_applied = null`.
  Why: A sensible default prevents new SKUs from exposing raw physical counts before a policy is configured.

- FR-021: Policies MUST support `active_from` and `active_to` timestamps; `active_to` is exclusive.
  Why: Seasonal caps and promotions need time-bounded overrides; without a window operators would need to manually swap policies at midnight.

- FR-022: `compute_display_quantity` MUST return a `reason` string describing how the quantity was derived.
  Why: Operations staff spend significant time explaining why a channel shows a particular number; a machine-generated reason eliminates that investigation.

- FR-023: The display-quantities endpoint MUST be read-only; it MUST NOT write any ledger entry, balance row, or outbox row.
  Why: Previewing what would be pushed must be safe to call repeatedly without side effects.

- FR-024: The system MUST accept an optional `sku_code` filter on the display-quantities endpoint.
  Why: Storefronts may carry thousands of SKUs; callers must be able to check a single SKU without retrieving the full list.

- FR-025: The display-quantities endpoint MUST be paginated.
  Why: A storefront may expose thousands of SKUs; unbounded reads would time out in production.

- FR-026: The system MUST store `manage_stocks` on the storefront; `manage_stocks = false` means this service is read-only for that storefront.
  Why: Some storefronts are imported for reporting only; marking them read-only prevents accidental policy edits from affecting an externally-managed channel.

- FR-027: API errors MUST use consistent JSON responses with machine-readable codes following M001 conventions.
  Why: Consumers contract against error codes, not message strings; consistency reduces integration surface.

- FR-028: All domain timestamps MUST be stored in UTC.
  Why: Consistent with M001; prevents active-window boundary bugs across DST transitions.

- FR-029: Migrations MUST run against SQLite for test execution.
  Why: Consistent with M001–M003; the CI test suite must not require a running Postgres instance.

- FR-030: The system MUST record who last modified a policy or safety stock row via an actor reference.
  Why: Audit requirement; if a policy caused an over-sell incident, the change author must be traceable.

## Non-Functional Requirements

- NFR-001: `compute_display_quantity` MUST be a pure function testable without HTTP or a database connection.
  Why: Purity makes mode formula tests fast and deterministic.

- NFR-002: Policy resolution MUST execute in a bounded number of queries; it MUST NOT issue one query per SKU in a loop.
  Why: Display-quantity previews over hundreds of SKUs must complete within a normal HTTP timeout.

- NFR-003: Controllers MUST delegate business rules to services or actions.

- NFR-004: The implementation MUST favor Laravel conventions over custom framework code.

- NFR-005: The display-quantities endpoint MUST respond correctly when the storefront has no policies yet configured (fall back to Sellable for all SKUs).

- NFR-006: The API MUST be explicit about conflicts, validation errors, and not-found references; it MUST NOT return 500 for domain errors.

## Key Entities

- Storefront: a named sales channel with a kind, credential blob, and location pool.
- StorefrontLocation: eligibility join between a storefront and a location; one row is primary.
- ChannelInventoryPolicy: time-windowed rule that maps a storefront+SKU to an exposure mode and priority.
- SafetyStock: admin-set buffer per tenant, SKU, and location; feeds Adjusted mode.
- DisplayQuantity: read-model output of `compute_display_quantity` — qty (nullable), mode_used, policy_applied, reason.
- ChannelExposureMode: discriminated union of seven mode variants with their parameters.

## Edge Cases

- Storefront with no locations attached (not valid; at least one location required for display-quantity calls).
- Storefront with locations but no `is_primary` row (should not arise after M004 enforcement; must return `inventory.no_eligible_location` if reached).
- Two policies with identical priority and identical specificity (system returns `inventory.policy_overlap` on write; concurrent creation resolved deterministically by `id` descending at read time if both exist).
- Policy whose `active_to` equals `active_from` (zero-length window, never active; should be rejected on write).
- `Hidden` mode with `qty = null` — the display row exists but sync must skip it.
- `manage_stocks = false` storefront — display-quantity still works; admin must not push through this service.
- Safety stock greater than available — `Adjusted` mode returns `0`, not negative.
- Backorder with `max_backorder = 0` — result is `0`; effectively disables backorder but keeps the mode stored.
- Multi-location storefront where one location has zero balance and another has positive — sum across all eligible locations before applying formula.
- Policy active window boundary: a policy with `active_to = now` is NOT active (exclusive upper bound).
- Named location in request that exists in the system but is not in the storefront's M2M — must return `inventory.no_eligible_location`, not 404.

## Assumptions

- M001 `inventory_balances` projection is stable and `available` is computed correctly.
- M002 `reserved` and `committed` columns are present on `inventory_balances`.
- M003 `incoming` column is present on `inventory_balances` (used by Backorder mode). If M003 is not deployed, `incoming` defaults to zero and Backorder degrades gracefully.
- Credentials JSON blob is stored and returned as-is; encryption at rest is a production infrastructure concern outside this spec.
- A storefront must have at least one eligible location before `display-quantities` can be called.
- ULIDs or auto-increment integers are acceptable for primary keys; UUIDs used in the Rust design are advisory.

## Dependencies

- PHP 8.3, Laravel 13, Pest 4.
- M001 stable: `inventory_balances` with `on_hand`, `available`, `safety_stock`.
- M002 stable: `reserved`, `committed` on `inventory_balances`.
- M003 advisory: `incoming` on `inventory_balances` (Backorder mode degrades to `available`-only if absent).

## Success Metrics

- All M004 automated tests pass.
- All seven mode formulas are proven by unit tests with known inputs.
- Policy resolution order is proven by tests with overlapping policies.
- Location resolution error is proven by tests with a named location outside the M2M.
- Display-quantities preview returns correct `reason` strings for each mode.
- No display-quantities call writes any database row.
