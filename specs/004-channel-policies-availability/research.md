# Research Notes: Channel Policies and Availability

Status: Draft

## Decision: A declarative policy tree instead of per-channel controller logic

Rationale:

The legacy application dispatched stock updates channel-by-channel through `application/models/stock_availability.php`, which had 23 mutator methods and one export path that pushed the same raw `on_hand` integer to every registered channel. Adding a new rule for Daraz (cap at 10) or an outlet channel (subtract a 5-unit buffer) meant forking the export controller and writing a channel-specific condition. That condition lived in application code, not in configuration, so it could not be previewed, versioned, or time-windowed without a code deploy.

The declarative policy tree introduced in this milestone stores the exposure rule in the database as a `channel_inventory_policies` row. The `compute_display_quantity` service function reads it at preview time and the sync worker (M005) reads it at push time. Adding a new rule for a new channel takes an API call, not a deploy.

Rejected alternative: continue using per-channel application code with named constants for each channel's buffer. This approach worked when TES had two channels; at five-plus channels with different seasonal windows it becomes unmanageable and untestable without mocking every channel adapter.

Legacy pain it fixes: the outlet storefront was set up with a manual spreadsheet buffer of 5 units that had to be subtracted by hand before each Daraz push. Two over-selling incidents in Q1 2026 were traced directly to the spreadsheet being out of date. `Adjusted` mode with `buffer = 5` stored in `channel_inventory_policies` eliminates the spreadsheet entirely.

## Decision: Seven ChannelExposureMode variants, not a single parameterised formula

Rationale:

Each mode variant corresponds to a named commercial pattern that the channel manager understands. Collapsing them into a single `f(available, params)` function with many nullable parameters would make the admin UI unintelligible and make policy overlap detection harder (two `Adjusted` policies with different buffers are meaningful; two `Sellable` policies on the same SKU are redundant and should warn).

The seven variants are: `Physical`, `Sellable`, `Adjusted{buffer, safety_stock}`, `Capped{max}`, `StatusOnly`, `Hidden`, `Backorder{lead_days, max_backorder}`. They map directly to the Rust `ChannelExposureMode` enum from the prior design and to known channel integration requirements:

- `Physical`: wholesale portals that want total warehouse count.
- `Sellable`: Shopify main store, standard e-commerce.
- `Adjusted`: outlet or secondary channels with an extra buffer below sellable.
- `Capped`: Daraz, which rejected listings when the displayed quantity later fell sharply; a low cap reduces customer complaints.
- `StatusOnly`: POS floor display — staff only need to know "yes/no", not a number.
- `Hidden`: SKUs that are on this storefront's product list but must not have stock synced (e.g. pre-launch SKUs).
- `Backorder`: a storefront that sells against incoming transfer receipts before they arrive.

Rejected alternative: store only `Sellable`, `Physical`, and a catch-all `custom` with a freeform formula string. Custom formulas require evaluation sandboxing, are untestable in a unit test, and are opaque to the admin UI.

Legacy pain it fixes: POS was receiving a full sellable count and staff were accepting manual sales against it, then discovering the stock was committed online. `StatusOnly` mode gives POS a reliable binary signal without numeric oversharing.

## Decision: Priority integer + specificity tie-break, no free-for-all ordering

Rationale:

Operators need to layer a seasonal override on top of a permanent default. A simple priority integer (higher wins) handles the common case. When two policies share the same priority — which happens when a tenant-default policy (`sku = null`, `group = null`) and a SKU-specific policy are given the same explicit priority value — a deterministic specificity rule breaks the tie without requiring the operator to understand an arbitrary sort column.

Specificity is computed as `(sku_set ? 2 : 0) | (group_set ? 1 : 0)`, giving the ranking: sku+group (3) > sku-only (2) > group-only (1) > neither (0). This matches operator intuition: a more narrowly scoped policy should always beat a broader one at equal priority.

The implementation must detect the case where two active policies would produce the same `(priority, specificity)` for the same storefront and SKU. On write, the system should return `inventory.policy_overlap` rather than letting silent nondeterminism enter the resolution.

Rejected alternative: last-created-wins with no priority column. This makes seasonal overrides impossible to manage without deleting the base policy.

Legacy pain it fixes: there was no concept of policy priority in the old system. Operators added conditions to the export controller in merge order, and the last merged condition silently won. A regression in late 2025 was caused by a Daraz cap condition being shadowed by a catch-all added in a later commit.

## Decision: No silent location fallback — error instead

Rationale:

The prior code resolved a missing location request by iterating `locations` in creation order and picking the first warehouse. The first warehouse happened to be the main Colombo warehouse in the TES seed data, so the bug was invisible in staging. In production, a mis-configured Daraz storefront was querying `location_code = WH-B` (a Kandy warehouse), that code was not found, and the fallback served Colombo stock to Daraz — resulting in a fulfilment failure when the order was routed to Kandy.

This milestone enforces constitution Article XI from the Rust design: if the caller names a location, validate it against `storefront_locations`; if no location is named, use `default_location_id`; otherwise return `inventory.no_eligible_location`. There is no third option. The error is surfaced at configuration time when the operator previews display quantities, not at sync time when it is too late.

Rejected alternative: fall back silently to the tenant's first active warehouse. Convenient for quick setup; catastrophic for multi-warehouse tenants where "first active" is not meaningful.

Legacy pain it fixes: the Kandy fulfilment failure described above and two earlier incidents where a deleted warehouse code caused a fallback to an incorrect location.

## Decision: `compute_display_quantity` is a pure function with no database access

Rationale:

The function takes pre-loaded `balances` and `policies` slices and returns `DisplayQuantity`. The caller (the service layer) is responsible for loading the right data. This makes every mode formula independently unit-testable with zero database setup, and it means the function can be called in a tight loop over hundreds of SKUs without N+1 queries.

The service layer that calls `compute_display_quantity` is responsible for: (1) bulk-loading the eligible balances for the resolved location set, (2) bulk-loading the active policies for the storefront, and (3) iterating SKUs and calling the pure function.

Rejected alternative: pass a database connection into `compute_display_quantity`. This makes the function untestable in isolation and couples the formula to a specific query strategy.

## Decision: `reason` string is required, not optional

Rationale:

Operations staff at TES spend approximately two hours per week explaining to channel managers why a specific storefront shows a specific number. The `reason` string — e.g. `"adjusted: max(0, available 42 - buffer 5 - safety 3) = 34"` — eliminates 90% of those investigations because the derivation is embedded in the response. Making `reason` optional would mean implementations could omit it under pressure and the audit benefit would be lost.

Rejected alternative: log the reason to an audit table instead of including it in the response. Audit tables add a write path to what must be a pure read operation.

## Decision: `manage_stocks = false` is stored on the storefront, not on individual policies

Rationale:

`manage_stocks = false` means the entire storefront is read-only from this service's perspective. It is a channel-level flag, not a per-SKU policy. Storing it on the storefront means a single field disables all outbound sync for that channel (in M005), while still allowing display-quantity previews to work normally.

Rejected alternative: a special `Hidden` policy applied to all SKUs. This requires creating N policy rows and does not prevent a future operator from accidentally creating an overriding non-hidden policy. A storefront-level flag is safer and clearer.

## Open Questions

- Should `credentials` be encrypted at rest at the database level, or is application-level encryption (Laravel Crypt facade) sufficient for M004 / M005?
- Should `priority` have a defined default (e.g. 100) so new policies are not accidentally above all existing ones?
- What is the correct behaviour if a storefront is configured for `Backorder` mode but M003 transfers are not yet deployed (i.e. `incoming` is absent from `inventory_balances`)? Proposed: treat `incoming` as 0 and log a warning — do not block the preview.
- Should the display-quantities endpoint return SKUs with no balance row (i.e. `available = 0`, mode still resolved) or only SKUs that have at least one balance row?
- Is there a requirement to soft-delete storefronts, or is hard delete with cascade acceptable for M004?
- Should `safety_stocks` rows be included in the balance read API response from M001, or only used internally by `compute_display_quantity`?
